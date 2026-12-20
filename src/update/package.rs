//! Only the exact Spofy variant loaded by this process is eligible for replacement.
use super::{Client, VERSION};
use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const API: &str = "https://api.github.com/repos/Makedonskiyy/Spofy/releases/latest";
const DOWNLOAD: &str = "https://github.com/Makedonskiyy/Spofy/releases/download";
const MAX_DLL: u64 = 128 << 20;
const MAX_ZIP: u64 = 512 << 20;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub(super) struct Offer {
    pub version: String,
    pub package: Option<Package>,
}

pub(super) struct Package {
    url: String,
    digest: String,
    size: u64,
    member: String,
    target: PathBuf,
    identity: Identity,
}

fn select(value: &Value, current: &str) -> Option<String> {
    let tag = value["tag_name"].as_str()?.strip_prefix('v')?;
    if tag.len() > 24 || value["draft"] != false || value["prerelease"] != false {
        return None;
    }
    let v = Version::parse(tag).ok()?;
    (v.pre.is_empty() && v.build.is_empty() && v > Version::parse(current).ok()?)
        .then(|| tag.into())
}

fn artifact(value: &Value, version: &str) -> Option<(String, String, u64)> {
    let name = format!("Spofy-v{version}-Windows-x64.zip");
    let url = format!("{DOWNLOAD}/v{version}/{name}");
    let mut assets = value["assets"]
        .as_array()?
        .iter()
        .filter(|a| a["name"] == name);
    let a = assets.next()?;
    let size = a["size"].as_u64()?;
    let hash = a["digest"].as_str()?.strip_prefix("sha256:")?;
    if assets.next().is_some()
        || a["browser_download_url"] != url
        || !(1..=MAX_ZIP).contains(&size)
        || hash.len() != 64
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    Some((url, hash.to_ascii_lowercase(), size))
}

fn member(version: &str, role: &str, dll: &str) -> String {
    let root = format!("Spofy-v{version}-Windows-x64");
    if role == "both" && dll == "dxgi.dll" {
        format!("{root}/dxgi.dll")
    } else {
        format!("{root}/bins/{role}/{dll}")
    }
}

fn package(value: &Value, version: &str, client: Client) -> Option<Package> {
    let (url, digest, size) = artifact(value, version)?;
    let target = crate::names::current_module_path()?;
    let name = target.file_name()?.to_str()?;
    // Wine/Proton also loads a PE proxy. Linux server and relay archives are never client assets.
    if !cfg!(target_arch = "x86_64")
        || !matches!(client.dll, "Spofy.dll" | "dxgi.dll" | "version.dll")
        || !(name.eq_ignore_ascii_case(client.dll)
            || (client.dll == "Spofy.dll" && name.eq_ignore_ascii_case("Spofy.asi")))
    {
        return None;
    }
    let identity = identity(&target).ok()?;
    Some(Package {
        url,
        digest,
        size,
        member: member(version, super::ROLE, client.dll),
        target,
        identity,
    })
}

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(4)
        .user_agent(concat!("Spofy/", env!("CARGO_PKG_VERSION")))
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build()
        .new_agent()
}

pub(super) fn check(client: Client) -> Result<Option<Offer>> {
    let mut response = match agent(8).get(API).call() {
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        r => r?,
    };
    let bytes = response
        .body_mut()
        .with_config()
        .limit(512 * 1024)
        .read_to_vec()?;
    let value: Value = serde_json::from_slice(&bytes)?;
    Ok(select(&value, VERSION).map(|version| Offer {
        package: package(&value, &version, client),
        version,
    }))
}

fn verified_archive(mut input: impl Read, size: u64, digest: &str) -> Result<File> {
    let mut archive = tempfile::tempfile()?;
    let mut hash = Sha256::new();
    let mut buf = [0u8; 32768];
    let mut total = 0;
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > size {
            return Err("Oversized download".into());
        }
        hash.update(&buf[..n]);
        archive.write_all(&buf[..n])?;
    }
    if total != size || format!("{:x}", hash.finalize()) != digest {
        crate::diagnostics::event("update.archive.mismatch");
        return Err("Invalid release digest or size".into());
    }
    archive.rewind()?;
    Ok(archive)
}

fn extract(archive: File, member: &str, output: &mut File) -> Result<()> {
    let mut zip = zip::ZipArchive::new(archive)?;
    let mut entry = zip.by_name(member)?;
    let len = entry.size();
    if !entry.is_file()
        || !(1..=MAX_DLL).contains(&len)
        || io::copy(&mut (&mut entry).take(len + 1), output)? != len
    {
        return Err("Invalid DLL length".into());
    }
    output.rewind()?;
    let mut dos = [0; 64];
    output.read_exact(&mut dos)?;
    let offset = u32::from_le_bytes(dos[60..].try_into()?) as u64;
    output.seek(io::SeekFrom::Start(offset))?;
    let mut pe = [0; 26];
    output.read_exact(&mut pe)?;
    if &dos[..2] != b"MZ"
        || &pe[..6] != b"PE\0\0\x64\x86"
        || pe[23] & 0x20 == 0
        || pe[24..26] != [0x0b, 0x02]
    {
        return Err("Expected x64 PE DLL".into());
    }
    output.sync_all()?;
    Ok(())
}

#[derive(PartialEq)]
struct Identity(u32, u32, u32, u32, u32);
fn identity(path: &Path) -> io::Result<Identity> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::*;
    let file = File::open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the live file handle and writable info buffer span the call.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if !file.metadata()?.is_file()
        || fs::symlink_metadata(path)?.file_type().is_symlink()
        || info.nNumberOfLinks != 1
    {
        return Err(io::Error::other("Unrecognized installation"));
    }
    Ok(Identity(
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
        info.ftLastWriteTime.dwHighDateTime,
        info.ftLastWriteTime.dwLowDateTime,
    ))
}

// Windows can rename a mapped image but cannot replace it in place. Keep
// both moves on the same volume and never overwrite a backup or a new install.
fn move_exclusive(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let (from, to) = (wide(from), wide(to));
    // SAFETY: both UTF-16 paths are terminated and live for this call.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn publish(staged: &Path, target: &Path, backup: &Path) -> io::Result<()> {
    move_exclusive(target, backup)?;
    if let Err(error) = move_exclusive(staged, target) {
        if let Err(rollback) = move_exclusive(backup, target) {
            crate::diagnostics::value(
                "update.rollback.os_error",
                rollback.raw_os_error().unwrap_or_default() as u64,
            );
        }
        return Err(error);
    }
    Ok(())
}

// Restore missing companion files only. A local override can target a different
// game build, so it must never be replaced by an unattended update.
fn stage_data(
    archive: File,
    member: &str,
    dir: &Path,
) -> Result<Vec<(tempfile::NamedTempFile, PathBuf)>> {
    let root = member.split_once('/').ok_or("Missing package root")?.0;
    let mut zip = zip::ZipArchive::new(archive)?;
    let dir = dir.join("Spofy");
    if !dir.try_exists()? {
        fs::create_dir(&dir)?;
    }
    use std::os::windows::fs::MetadataExt;
    let meta = fs::symlink_metadata(&dir)?;
    if !meta.is_dir()
        || meta.file_attributes()
            & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT
            != 0
    {
        return Err("Invalid Spofy directory".into());
    }
    let mut pending = Vec::new();
    for (name, max) in [("rvas.json", 1 << 20), ("names.json", 16 << 20)] {
        let mut entry = zip.by_name(&format!("{root}/Spofy/{name}"))?;
        let len = entry.size();
        if !entry.is_file() || !(1..=max).contains(&len) {
            return Err("Invalid companion file".into());
        }
        let mut bytes = Vec::with_capacity(len as usize);
        if (&mut entry).take(len + 1).read_to_end(&mut bytes)? as u64 != len {
            return Err("Incomplete companion file".into());
        }
        let data: Value = serde_json::from_slice(&bytes)?;
        let valid = if name == "rvas.json" {
            data["hooks"]["main_tick_callsite"]
                .as_str()
                .and_then(|v| u64::from_str_radix(v.trim_start_matches("0x"), 16).ok())
                .is_some_and(|v| v != 0)
        } else {
            data["vehicles"].as_object().is_some_and(|v| !v.is_empty())
        };
        if !valid {
            return Err("Empty companion data".into());
        }
        let target = dir.join(name);
        if target.try_exists()? {
            identity(&target)?;
            continue;
        }
        let mut file = tempfile::NamedTempFile::new_in(&dir)?;
        file.write_all(&bytes)?;
        file.as_file().sync_all()?;
        pending.push((file, target));
    }
    Ok(pending)
}

impl Package {
    pub fn install(&self) -> Result<()> {
        let mut response = agent(180).get(&self.url).call()?;
        let archive = verified_archive(response.body_mut().as_reader(), self.size, &self.digest)?;
        self.stage(archive)
    }

    fn stage(&self, archive: File) -> Result<()> {
        let dir = self.target.parent().ok_or("Missing module directory")?;
        let mut staged = tempfile::Builder::new()
            .prefix(".spofy-")
            .tempfile_in(dir)?;
        extract(archive.try_clone()?, &self.member, staged.as_file_mut())
            .inspect_err(|_| crate::diagnostics::event("update.archive.invalid_module"))?;
        let staged = staged.into_temp_path();
        let pending = stage_data(archive, &self.member, dir)?;
        if identity(&self.target)? != self.identity {
            return Err("Module changed since startup".into());
        }
        let mut backup = self.target.as_os_str().to_owned();
        backup.push(format!(".spofy-v{VERSION}.bak"));
        let mut installed = Vec::new();
        let result = (|| -> Result<()> {
            for (file, path) in pending {
                let key = identity(file.path())?;
                file.persist_noclobber(&path)?;
                installed.push((path, key));
            }
            publish(&staged, &self.target, Path::new(&backup)).inspect_err(|e| {
                crate::diagnostics::value(
                    "update.publish.os_error",
                    e.raw_os_error().unwrap_or_default() as u64,
                );
            })?;
            Ok(())
        })();
        result.inspect_err(|_| {
            for (path, key) in installed {
                if identity(&path).ok() == Some(key) {
                    let _ = fs::remove_file(path);
                }
            }
        })
    }
}

// Optional community renders from afkarxyz (Menyoo PR #170). This path runs
// only after the user selects the download action in the vehicle spawner.
static PHOTOS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
const BUSY: u8 = 1;
const DONE: u8 = 2;
const FAILED: u8 = 3;

pub(crate) fn photo_label(lang: &str) -> &'static str {
    let busy = PHOTOS.load(std::sync::atomic::Ordering::Acquire) == BUSY;
    let labels = match lang.split('-').next() {
        Some("ru") => ["Загрузить фото машин", "Загрузка фото…"],
        Some("de") => ["Fahrzeugbilder laden", "Bilder werden geladen…"],
        Some("fr") => ["Télécharger les photos", "Téléchargement…"],
        Some("it") => ["Scarica foto veicoli", "Download…"],
        Some("es") => ["Descargar fotos de vehículos", "Descargando…"],
        Some("pt") => ["Baixar fotos dos veículos", "Baixando…"],
        Some("tr") => ["Araç fotoğraflarını indir", "İndiriliyor…"],
        Some("zh") if lang.ends_with("TW") => ["下載載具圖片", "下載中…"],
        Some("zh") => ["下载载具图片", "下载中…"],
        _ => ["Download vehicle photos", "Downloading photos…"],
    };
    labels[busy as usize]
}

fn install_photos(root: &Path) -> Result<()> {
    const URL: &str =
        "https://github.com/afkarxyz/menyoo-dx12/releases/download/previews/previews.zip";
    const DIGEST: &str = "d871321559584517f2a1056e2165ff443b84294c501e025e06b2fc06a4961711";
    let dest = root.join("previews.zip");
    if dest.try_exists()? {
        identity(&dest)?;
        if crate::previews::vehicles::has_photo_pack(root) {
            return Ok(());
        }
        return Err("Existing preview archive was not replaced".into());
    }
    std::fs::create_dir_all(root)?;
    let mut response = agent(90).get(URL).call()?;
    let mut file = verified_archive(response.body_mut().as_reader(), 5453350, DIGEST)?;
    let mut tmp = tempfile::NamedTempFile::new_in(root)?;
    io::copy(&mut file, &mut tmp)?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(dest)?;
    Ok(())
}

pub(crate) fn download_photos(root: PathBuf) {
    use std::sync::atomic::Ordering::*;
    if cfg!(test) {
        return;
    }
    if PHOTOS.compare_exchange(0, BUSY, AcqRel, Acquire).is_err() {
        return;
    }
    if std::thread::Builder::new()
        .name("spofy-photos".into())
        .spawn(move || {
            let result = if install_photos(&root).is_ok() {
                DONE
            } else {
                FAILED
            };
            PHOTOS.store(result, Release);
        })
        .is_err()
    {
        PHOTOS.store(FAILED, Release);
    }
}

pub(crate) fn photos_result() -> Option<bool> {
    use std::sync::atomic::Ordering::*;
    let result = PHOTOS.load(Acquire);
    if !matches!(result, DONE | FAILED) {
        return None;
    }
    PHOTOS.store(0, Release);
    Some(result == DONE)
}

#[cfg(test)]
mod tests;

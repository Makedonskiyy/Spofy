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
    if (super::ROLE != "both" && client.dll != "dxgi.dll")
        || !cfg!(target_arch = "x86_64")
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
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(rustls::crypto::ring::default_provider().into())
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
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

// A single rename keeps the loaded image alive and publishes the new file only for
// subsequent opens. Never unlink the running module, even when the file system
// does not support POSIX replacement of an open DLL.
fn publish(staged: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::*;
    let file = File::options().access_mode(DELETE).open(staged)?;
    let name: Vec<u16> = target.as_os_str().encode_wide().collect();
    let bytes = name.len() * 2;
    let size = std::mem::size_of::<FILE_RENAME_INFO>() + bytes;
    let mut storage = vec![0u64; size.div_ceil(8)];
    let info = storage.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    // SAFETY: zeroed, aligned variable-length FILE_RENAME_INFO with space for
    // all UTF-16 code units. Flags are REPLACE_IF_EXISTS | POSIX_SEMANTICS.
    let ok = unsafe {
        (*info).Anonymous.Flags = 3;
        (*info).FileNameLength = bytes as u32;
        std::ptr::copy_nonoverlapping(
            name.as_ptr(),
            std::ptr::addr_of_mut!((*info).FileName).cast(),
            name.len(),
        );
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileRenameInfoEx,
            info.cast(),
            size as u32,
        )
    };
    if ok == 0 {
        return fs::rename(staged, target);
    }
    Ok(())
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
        extract(archive, &self.member, staged.as_file_mut())
            .inspect_err(|_| crate::diagnostics::event("update.archive.invalid_module"))?;
        let staged = staged.into_temp_path();
        if identity(&self.target)? != self.identity {
            return Err("Module changed since startup".into());
        }
        let mut backup = self.target.as_os_str().to_owned();
        backup.push(format!(".spofy-v{VERSION}.bak"));
        // Exclusive backup creation also serializes simultaneous updaters.
        let mut copy = tempfile::NamedTempFile::new_in(dir)?;
        io::copy(&mut File::open(&self.target)?, &mut copy)?;
        copy.as_file().sync_all()?;
        copy.persist_noclobber(backup)?;
        if identity(&self.target)? != self.identity {
            return Err("Module changed during backup".into());
        }
        publish(&staged, &self.target).inspect_err(|e| {
            crate::diagnostics::value(
                "update.publish.os_error",
                e.raw_os_error().unwrap_or_default() as u64,
            )
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;

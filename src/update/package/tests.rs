use super::*;
use serde_json::json;

#[test]
fn fallback_requires_one_stable_full_client_and_its_checksum() {
    let hash = "ab".repeat(32);
    let full = format!("{hash}  Spofy-v4.6.2-Windows-x64.zip");
    let online = format!("{hash}  Spofy-Online-v4.6.2-Windows-x64.zip");
    assert_eq!(
        manifest_entry(&format!("{online}\r\n{full}")),
        Some(("4.6.2".into(), hash))
    );
    for bad in [
        online,
        full.replace("4.6.2", "4.6.2-rc.1"),
        full.replace("4.6.2", "../4.6.2"),
        full.replace("ab", "z0"),
        format!("{full}\n{full}"),
    ] {
        assert!(manifest_entry(&bad).is_none());
    }
}

#[test]
fn only_newer_stable_versions_and_exact_client_assets() {
    let mut r = json!({"draft":false,"prerelease":false,"tag_name":"v4.10.1","assets":[
        {"name":"spofy-server-v4.10.1-linux-x86_64-musl.tar.gz"},
        {"name":"Spofy-v4.10.1-Windows-x64.zip","size":300,"digest":format!("sha256:{}","ab".repeat(32)),
        "browser_download_url":format!("{DOWNLOAD}/v4.10.1/Spofy-v4.10.1-Windows-x64.zip")}
    ]});
    assert_eq!(select(&r, "4.9.9").as_deref(), Some("4.10.1"));
    assert!(artifact(&r, "4.10.1").is_some());
    for v in ["4.10.1", "5.0.0"] {
        assert!(select(&r, v).is_none());
    }
    for key in ["draft", "prerelease"] {
        r[key] = json!(true);
        assert!(select(&r, "4.9.9").is_none());
        r[key] = json!(false);
    }
    for tag in ["v5.0.0-rc.1", "v5.0.0+build", "latest", "v4.10.1/../file"] {
        r["tag_name"] = json!(tag);
        assert!(select(&r, "4.9.9").is_none());
    }
    for (key, bad) in [
        ("size", json!(MAX_ZIP + 1)),
        ("digest", Value::Null),
        ("browser_download_url", json!("https://example.org/a")),
    ] {
        let mut copy = r.clone();
        copy["assets"][1][key] = bad;
        assert!(artifact(&copy, "4.10.1").is_none());
    }
    let a = r["assets"][1].clone();
    r["assets"] = json!([a, a]);
    assert!(artifact(&r, "4.10.1").is_none());
}

#[test]
fn digest_and_stream_length_must_both_match() {
    let digest = format!("{:x}", Sha256::digest(b"abc"));
    for (bytes, size) in [(b"bad".as_slice(), 3), (b"abc", 2), (b"abc", 4)] {
        assert!(verified_archive(bytes, size, &digest).is_err());
    }
    assert!(verified_archive(&b"abc"[..], 3, &digest).is_ok());
}

fn archive(member: &str, bytes: &[u8]) -> File {
    let mut zip = zip::ZipWriter::new(tempfile::tempfile().unwrap());
    for name in ["../spofy.ini", member] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(bytes).unwrap();
    }
    if let Some((root, _)) = member.split_once('/') {
        for name in ["rvas.json", "names.json"] {
            zip.start_file(
                format!("{root}/Spofy/{name}"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(&fs::read(format!("config/{name}")).unwrap())
                .unwrap();
        }
    }
    zip.finish().unwrap()
}

#[test]
fn mismatched_local_header_is_rejected_before_copying() {
    let mut writer = zip::ZipWriter::new(tempfile::tempfile().unwrap());
    writer
        .start_file("Spofy.dll", zip::write::SimpleFileOptions::default())
        .unwrap();
    writer.write_all(&[0; 96]).unwrap();
    let mut file = writer.finish().unwrap();
    file.seek(io::SeekFrom::Start(30)).unwrap();
    file.write_all(b"X").unwrap();
    file.rewind().unwrap();
    let mut out = tempfile::tempfile().unwrap();
    assert!(extract(file, "Spofy.dll", &mut out).is_err());
    assert_eq!(out.metadata().unwrap().len(), 0);
}

#[test]
fn only_the_loaded_variant_changes_and_previous_file_stays_readable() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("Spofy.dll");
    fs::write(&target, b"previous").unwrap();
    let mut previous = File::open(&target).unwrap();
    let p = Package {
        url: String::new(),
        digest: String::new(),
        size: 1,
        identity: identity(&target).unwrap(),
        target,
        member: member("5.0.0", "both", "Spofy.dll"),
    };
    assert_eq!(p.member, "Spofy-v5.0.0-Windows-x64/bins/both/Spofy.dll");
    assert_eq!(
        member("5.0.0", "both", "dxgi.dll"),
        "Spofy-v5.0.0-Windows-x64/dxgi.dll"
    );
    assert_eq!(
        member("5.0.0", "online", "dxgi.dll"),
        "Spofy-v5.0.0-Windows-x64/bins/online/dxgi.dll"
    );
    // Synthetic headers, no code is ever loaded.
    let mut data = [0u8; 96];
    data[..2].copy_from_slice(b"MZ");
    data[60] = 64;
    data[64..70].copy_from_slice(b"PE\0\0\x64\x86");
    data[87] = 0x20;
    data[88..90].copy_from_slice(&[11, 2]);
    assert!(p.stage(archive(&p.member, b"invalid")).is_err());
    assert!(p.stage(archive("dxgi.dll", &data)).is_err());
    assert_eq!(fs::read(&p.target).unwrap(), b"previous");
    let backup = dir.path().join(format!("Spofy.dll.spofy-v{VERSION}.bak"));
    fs::write(&backup, b"existing").unwrap();
    assert!(p.stage(archive(&p.member, &data)).is_err());
    assert!(!dir.path().join("Spofy/rvas.json").exists());
    fs::remove_file(backup).unwrap();
    let custom = dir.path().join("Spofy/names.json");
    fs::write(&custom, b"custom").unwrap();
    p.stage(archive(&p.member, &data)).unwrap();
    assert_eq!(fs::read(custom).unwrap(), b"custom");
    assert_eq!(
        fs::read(dir.path().join("Spofy/rvas.json")).unwrap(),
        fs::read("config/rvas.json").unwrap()
    );
    assert_eq!(fs::read(&p.target).unwrap(), data);
    assert_eq!(
        fs::read(dir.path().join(format!("Spofy.dll.spofy-v{VERSION}.bak"))).unwrap(),
        b"previous"
    );
    let mut original = String::new();
    previous.read_to_string(&mut original).unwrap();
    assert_eq!(original, "previous");
    assert!(!dir.path().join("spofy.ini").exists());
    assert!(p.stage(archive(&p.member, &data)).is_err());
}

#[test]
fn replacing_a_mapped_image_preserves_the_original_without_executing_it() {
    use std::{os::windows::io::AsRawHandle, ptr::null};
    use windows_sys::Win32::{Foundation::CloseHandle, System::Memory::*};

    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("Spofy.dll");
    let staged = dir.path().join("new");
    let backup = dir.path().join("backup");
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    let original = fs::read(system.join("System32/version.dll")).unwrap();
    fs::write(&target, &original).unwrap();
    fs::write(&staged, b"replacement").unwrap();
    let file = File::open(&target).unwrap();
    // SAFETY: map a private test copy as an image, never execute it, and
    // release the view and handle before checking the result.
    let result = unsafe {
        let map = CreateFileMappingW(
            file.as_raw_handle(),
            null(),
            PAGE_READONLY | SEC_IMAGE_NO_EXECUTE,
            0,
            0,
            null(),
        );
        assert!(!map.is_null());
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
        CloseHandle(map);
        assert!(!view.Value.is_null());
        let result = publish(&staged, &target, &backup);
        UnmapViewOfFile(view);
        result
    };
    result.unwrap();
    assert_eq!(fs::read(backup).unwrap(), original);
    assert_eq!(fs::read(target).unwrap(), b"replacement");
}

#[test]
fn failed_publish_rolls_back_and_never_clobbers_a_backup() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("Spofy.dll");
    let staged = dir.path().join("missing");
    let backup = dir.path().join("backup");
    fs::write(&target, b"original").unwrap();
    assert!(publish(&staged, &target, &backup).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"original");
    assert!(!backup.exists());
    fs::write(&backup, b"existing").unwrap();
    fs::write(&staged, b"new").unwrap();
    assert!(publish(&staged, &target, &backup).is_err());
    assert_eq!(fs::read(backup).unwrap(), b"existing");
    assert_eq!(fs::read(target).unwrap(), b"original");
}

#[test]
fn bundled_game_data_works_without_a_previous_installation() {
    let source = fs::read_to_string("config/rvas.json").unwrap();
    let map = crate::trainer::RvaTable::load_from_json_str(&source);
    assert_ne!(map.main_tick_callsite, 0);
    if crate::trainer::has_embedded_rvas() && crate::names::has_embedded_names() {
        let dir = tempfile::tempdir().unwrap();
        let fallback = crate::trainer::RvaTable::load(dir.path());
        assert_eq!(fallback.main_tick_callsite, map.main_tick_callsite);
        assert_eq!(
            crate::names::lookup_vehicle(0x98616824b640027a).as_deref(),
            Some("Truffade Thrax")
        );
    }
}

// Called with the local release candidate by the packaging job. Without the
// override this is an explicit end-to-end check of the public, anonymous API.
#[test]
#[ignore = "requires a packaged ZIP or the matching published GitHub release"]
fn verify_release_update() -> Result<()> {
    let archive = if let Some(path) = std::env::var_os("SPOFY_RELEASE_ZIP") {
        assert!(crate::trainer::has_embedded_rvas());
        assert!(crate::names::has_embedded_names());
        bundled_game_data_works_without_a_previous_installation();
        let path = PathBuf::from(path);
        assert_eq!(
            path.file_name().unwrap().to_str().unwrap(),
            format!("Spofy-v{VERSION}-Windows-x64.zip")
        );
        let mut file = File::open(path)?;
        let mut hash = Sha256::new();
        let size = io::copy(&mut file, &mut hash)?;
        file.rewind()?;
        verified_archive(file, size, &format!("{:x}", hash.finalize()))?
    } else {
        let mut response = agent(8).get(API).call()?;
        let data = response
            .body_mut()
            .with_config()
            .limit(512 * 1024)
            .read_to_vec()?;
        let release: Value = serde_json::from_slice(&data)?;
        assert_eq!(select(&release, "4.4.0").as_deref(), Some(VERSION));
        assert!(select(&release, VERSION).is_none());
        let (url, digest, size) = artifact(&release, VERSION).expect("missing verified client");
        let mut response = agent(180).get(&url).call()?;
        verified_archive(response.body_mut().as_reader(), size, &digest)?
    };
    for (role, dll) in [
        ("both", "Spofy.dll"),
        ("both", "dxgi.dll"),
        ("both", "version.dll"),
        ("trainer", "dxgi.dll"),
        ("trainer", "Spofy.dll"),
        ("trainer", "version.dll"),
        ("online", "dxgi.dll"),
        ("online", "Spofy.dll"),
        ("online", "version.dll"),
    ] {
        let dir = tempfile::tempdir()?;
        let target = dir.path().join(dll);
        fs::write(&target, b"old client")?;
        let config = dir.path().join("spofyConfig.ini");
        fs::write(&config, b"preserve")?;
        let package = Package {
            url: String::new(),
            digest: String::new(),
            size: 0,
            identity: identity(&target)?,
            target,
            member: member(VERSION, role, dll),
        };
        let _open = File::open(&package.target)?;
        package.stage(archive.try_clone()?)?;
        assert!(fs::metadata(&package.target)?.len() > 65536);
        assert_eq!(fs::read(config)?, b"preserve");
        for name in ["rvas.json", "names.json"] {
            assert_eq!(
                Sha256::digest(fs::read(dir.path().join("Spofy").join(name))?),
                Sha256::digest(fs::read(format!("config/{name}"))?)
            );
        }
        let backup = dir.path().join(format!("{dll}.spofy-v{VERSION}.bak"));
        assert_eq!(fs::read(backup)?, b"old client");
        println!("Verified {}", package.member);
    }
    Ok(())
}

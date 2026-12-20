use super::*;
use serde_json::json;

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
    zip.finish().unwrap()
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
    p.stage(archive(&p.member, &data)).unwrap();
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

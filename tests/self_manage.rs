//! Exercise standalone commands exclusively in a temporary prefix.
use std::fs;
use std::process::Command;

#[test]
fn package_owned_ii_routes_explicit_update_to_native_backend() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let binary = dir.path().join("ii");
    fs::copy(env!("CARGO_BIN_EXE_ii"), &binary).unwrap();
    let query = dir.path().join("dpkg-query");
    fs::write(&query, "#!/bin/sh\nprintf 'ii: %s\\n' \"$2\"\n").unwrap();
    fs::set_permissions(&query, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(
        "{}:{}",
        dir.path().display(),
        std::env::var("PATH").unwrap()
    );
    let output = Command::new(&binary)
        .args(["--dry-run", "update", "ii"])
        .env("PATH", path)
        .env("HOME", dir.path())
        .env("XDG_CONFIG_HOME", dir.path().join("config"))
        .env("XDG_DATA_HOME", dir.path().join("data"))
        .env("XDG_CACHE_HOME", dir.path().join("cache"))
        .output()
        .unwrap();
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{message}");
    assert!(message.contains("sys:ii"), "{message}");
    assert!(!dir.path().join(".ii-install.json").exists());
}

#[test]
fn standalone_receipt_controls_removal() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let ii = bin.join("ii");
    fs::copy(env!("CARGO_BIN_EXE_ii"), &ii).unwrap();
    let run = |args: &[&str]| {
        Command::new(&ii)
            .env("HOME", dir.path())
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .env("XDG_DATA_HOME", dir.path().join("data"))
            .env("XDG_CACHE_HOME", dir.path().join("cache"))
            .args(args)
            .output()
            .unwrap()
    };
    let info = run(&["self-info", "--json"]);
    assert!(info.status.success());
    let json: serde_json::Value = serde_json::from_slice(&info.stdout).unwrap();
    assert_eq!(json["update_eligible"], false);
    assert!(run(&["self-register", "--release", "v1.0.0"])
        .status
        .success());
    assert!(run(&["--dry-run", "self-uninstall", "-y"]).status.success());
    assert!(ii.exists());
    assert!(run(&["self-uninstall", "-y"]).status.success());
    assert!(!ii.exists());
}

#[test]
fn installer_rejects_unsigned_release() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let curl = dir.path().join("curl");
    fs::write(&curl, "#!/bin/bash\nexit 22\n").unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(
        "{}:{}",
        dir.path().display(),
        std::env::var("PATH").unwrap()
    );
    let output = Command::new("bash")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args([
            "--install-dir",
            dir.path().join("bin").to_str().unwrap(),
            "v1.2.3",
        ])
        .env("PATH", path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!dir.path().join("bin/ii").exists());
}

//! Exercise standalone commands exclusively in a temporary prefix.
use std::fs;
use std::process::Command;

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
fn installer_registers_and_uninstalls_in_temporary_prefix() {
    use sha2::{Digest, Sha256};
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let fixture = dir.path().join("assets");
    let tools = dir.path().join("tools");
    let prefix = dir.path().join("prefix/bin");
    fs::create_dir_all(&fixture).unwrap();
    fs::create_dir_all(&tools).unwrap();
    fs::create_dir_all(&prefix).unwrap();
    let archive_name = format!("ii-v1.2.3-{}-linux.tar.gz", std::env::consts::ARCH);
    let archive = fixture.join(&archive_name);
    let binary = std::path::Path::new(env!("CARGO_BIN_EXE_ii"));
    assert!(Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(binary.parent().unwrap())
        .arg(binary.file_name().unwrap())
        .status()
        .unwrap()
        .success());
    let hash = format!("{:x}", Sha256::digest(fs::read(&archive).unwrap()));
    fs::write(
        fixture.join("SHA256SUMS"),
        format!("{hash}  ./{archive_name}\n"),
    )
    .unwrap();
    let curl = tools.join("curl");
    fs::write(
        &curl,
        r#"#!/bin/bash
set -eu
out=""
url=""
while (($#)); do
    case "$1" in
        -o) out="$2"; shift 2 ;;
        https://*) url="$1"; shift ;;
        *) shift ;;
    esac
done
name="${url##*/}"
[[ "$name" != SHA256SUMS.sig && "$name" != SHA256SUMS.pem && -f "$FIXTURE/$name" ]] || exit 22
cp "$FIXTURE/$name" "$out"
"#,
    )
    .unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", tools.display(), std::env::var("PATH").unwrap());
    // Cosign is optional for the installer; provide a fixture verifier for this isolated test.
    let cosign = tools.join("cosign");
    fs::write(&cosign, "#!/bin/bash\nexit 0\n").unwrap();
    fs::set_permissions(&cosign, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(fixture.join("SHA256SUMS.sig"), b"fixture").unwrap();
    fs::write(fixture.join("SHA256SUMS.pem"), b"fixture").unwrap();
    fs::write(&curl, fs::read_to_string(&curl).unwrap()
        .replace("[[ \"$name\" != SHA256SUMS.sig && \"$name\" != SHA256SUMS.pem && -f \"$FIXTURE/$name\" ]]", "[[ -f \"$FIXTURE/$name\" ]]")).unwrap();
    let output = Command::new("bash")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .args(["--install-dir"])
        .arg(&prefix)
        .arg("v1.2.3")
        .env("PATH", &path)
        .env("FIXTURE", &fixture)
        .env("HOME", dir.path())
        .env("XDG_CONFIG_HOME", dir.path().join("config"))
        .env("XDG_DATA_HOME", dir.path().join("data"))
        .env("XDG_CACHE_HOME", dir.path().join("cache"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(prefix.join(".ii-install.json").exists());
    assert!(dir.path().join("data/ii/ii.db").exists());
    let removed = Command::new(prefix.join("ii"))
        .args(["self-uninstall", "-y"])
        .env("HOME", dir.path())
        .env("XDG_CONFIG_HOME", dir.path().join("config"))
        .env("XDG_DATA_HOME", dir.path().join("data"))
        .env("XDG_CACHE_HOME", dir.path().join("cache"))
        .output()
        .unwrap();
    assert!(
        removed.status.success(),
        "{}",
        String::from_utf8_lossy(&removed.stderr)
    );
    assert!(!prefix.join("ii").exists());
    let db = rusqlite::Connection::open(dir.path().join("data/ii/ii.db")).unwrap();
    let events: i64 = db
        .query_row("SELECT COUNT(*) FROM ii_installation_events", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(events, 2);
}

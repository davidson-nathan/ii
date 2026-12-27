//! Check the guided installer presentation without executing the installer.

#[test]
fn guided_setup_contains_stages_and_completion() {
    let script = include_str!("../install.sh");
    for stage in [
        r#"print_stage 1 "System detection""#,
        r#"print_stage 2 "Download and verify release""#,
        r#"print_stage 2 "Build from source""#,
        r#"print_stage 3 "Install ii""#,
        r#"print_stage 4 "Complete""#,
    ] {
        assert!(script.contains(stage), "Missing stage: {stage}");
    }
    assert!(script.contains("[####################]"));
    assert!(script.contains("100%%"));
    assert!(script.contains("Run: ii --help"));
}

#[test]
fn invalid_option_does_not_remove_existing_binary() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    let binary = dir.path().join("ii");
    fs::write(&binary, "existing binary").unwrap();
    let sudo = dir.path().join("sudo");
    fs::write(&sudo, "#!/bin/bash\nexit 1\n").unwrap();
    fs::set_permissions(sudo, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(
        "{}:{}",
        dir.path().display(),
        std::env::var("PATH").unwrap()
    );
    let output = Command::new("bash")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .arg("--unknown-option")
        .env("PATH", path)
        .env("INSTALL_DIR", dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read_to_string(binary).unwrap(), "existing binary");
}

#[test]
fn release_installer_pins_the_matching_tag_and_archive() {
    use std::fs;
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::copy(root.join("install.sh"), dir.path().join("install.sh")).unwrap();
    fs::write(dir.path().join("ii-v1.2.3-x86_64-linux.tar.gz"), b"archive").unwrap();
    let status = Command::new("python3")
        .arg(root.join("scripts/pin-installer.py"))
        .arg(dir.path())
        .env("GITHUB_REF_NAME", "v1.2.3")
        .status()
        .unwrap();
    assert!(status.success());
    let installer = dir.path().join("install.sh");
    let contents = fs::read_to_string(&installer).unwrap();
    assert!(contents.contains(r#"readonly INSTALLER_RELEASE_TAG="v1.2.3""#));
    assert!(contents.contains("ii-v1.2.3-x86_64-linux.tar.gz)"));
    assert!(Command::new("bash")
        .arg("-n")
        .arg(installer)
        .status()
        .unwrap()
        .success());
}

#[test]
fn release_pinning_rejects_mismatched_archives() {
    use std::fs;
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::copy(root.join("install.sh"), dir.path().join("install.sh")).unwrap();
    fs::write(dir.path().join("ii-v9.9.9-x86_64-linux.tar.gz"), b"archive").unwrap();
    let status = Command::new("python3")
        .arg(root.join("scripts/pin-installer.py"))
        .arg(dir.path())
        .env("GITHUB_REF_NAME", "v1.2.3")
        .output()
        .unwrap()
        .status;
    assert!(!status.success());
}

#[test]
fn interrupted_install_restores_binary_and_receipt() {
    use std::fs;
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    let temporary = dir.path().join("temporary");
    fs::create_dir(&bin).unwrap();
    fs::create_dir(&temporary).unwrap();
    fs::write(bin.join("ii"), "new").unwrap();
    fs::write(bin.join(".ii-install.json"), "new receipt").unwrap();
    fs::write(temporary.join("old"), "old").unwrap();
    fs::write(temporary.join("receipt"), "old receipt").unwrap();

    let script = include_str!("../install.sh");
    let rollback = script
        .split_once("rollback_install() {")
        .unwrap()
        .1
        .split_once(
            "# ==============================================================================",
        )
        .unwrap()
        .0;
    let cleanup = script
        .split_once("cleanup_on_exit() {")
        .unwrap()
        .1
        .split_once("# Set up signal handlers")
        .unwrap()
        .0;
    let harness = format!(
        "set -eu\nprint_warning() {{ :; }}\nprint_info() {{ :; }}\nrun_sudo() {{ \"$@\"; }}\nrollback_install() {{ {rollback}\ncleanup_on_exit() {{ {cleanup}\ntrap cleanup_on_exit EXIT\nexit 130"
    );
    let status = Command::new("bash")
        .args(["-c", &harness])
        .env("INSTALL_DIR", &bin)
        .env("TMP_BASE", &temporary)
        .env("PREV_BIN_BACKUP", temporary.join("old"))
        .env("PREV_RECEIPT_BACKUP", temporary.join("receipt"))
        .env("ROLLBACK_READY", "true")
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(130));
    assert_eq!(fs::read_to_string(bin.join("ii")).unwrap(), "old");
    assert_eq!(
        fs::read_to_string(bin.join(".ii-install.json")).unwrap(),
        "old receipt"
    );
    assert!(!temporary.exists());
}

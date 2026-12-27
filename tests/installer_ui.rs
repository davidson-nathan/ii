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

use crate::common::TestEnv;
use predicates::prelude::*;

#[test]
fn test_cli_cross_help() {
    let env = TestEnv::new();
    env.cmd()
        .args(["cross", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Cross-distro"));
}

#[test]
fn test_cli_cross_install_help() {
    let env = TestEnv::new();
    env.cmd()
        .args(["cross", "install", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Package(s) to install"));
}

#[test]
fn test_cli_cross_install_without_repos_reports_current_message() {
    let env = TestEnv::new();
    env.cmd()
        .args(["cross", "install", "deb:curl"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No repositories configured."));
}

#[test]
fn test_cli_cross_install_accepts_multiple_current_prefixes_without_repos() {
    let env = TestEnv::new();
    env.cmd()
        .args([
            "cross",
            "install",
            "deb:curl",
            "rpm:nginx",
            "tar:vscode",
            "tarball:zed",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("No repositories configured."));
}

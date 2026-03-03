use crate::common::TestEnv;
use predicates::prelude::*;

#[test]
fn test_cli_install_help() {
    let env = TestEnv::new();
    env.cmd()
        .args(["install", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Install one or more packages"));
}

#[test]
fn test_cli_install_empty_args() {
    let env = TestEnv::new();
    env.cmd()
        .arg("install")
        .assert()
        .success()
        .stdout(predicate::str::contains("Installing 0 package(s)"));
}

#[test]
fn test_cli_install_direct_cross_package_fails_without_repos() {
    let env = TestEnv::new();
    env.cmd().args(["install", "deb:curl"]).assert().failure();
}

#[test]
fn test_cli_version_output() {
    let env = TestEnv::new();
    env.cmd()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("ii "));
}

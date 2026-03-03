use crate::common::TestEnv;
use predicates::prelude::*;

#[test]
fn test_cli_update_help() {
    let env = TestEnv::new();
    env.cmd()
        .args(["update", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Update all packages"));
}

#[test]
fn test_cli_refresh_help() {
    let env = TestEnv::new();
    env.cmd()
        .args(["refresh", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Refresh package manager cache"));
}

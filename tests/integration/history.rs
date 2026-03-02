use crate::common::TestEnv;
use predicates::prelude::*;

#[test]
fn test_cli_history_help() {
    let env = TestEnv::new();
    env.cmd()
        .args(["history", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Show operation history"));
}

#[test]
fn test_cli_history_no_args() {
    let env = TestEnv::new();
    env.cmd().arg("history").assert().success();
}

#[test]
fn test_cli_history_with_limit() {
    let env = TestEnv::new();
    env.cmd()
        .args(["history", "--limit", "10"])
        .assert()
        .success();
}

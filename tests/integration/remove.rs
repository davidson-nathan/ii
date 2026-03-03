use crate::common::TestEnv;
use predicates::prelude::*;

#[test]
fn test_cli_remove_help() {
    let env = TestEnv::new();
    env.cmd()
        .args(["remove", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Remove one or more packages"));
}

#[test]
fn test_cli_remove_empty_args() {
    let env = TestEnv::new();
    env.cmd()
        .arg("remove")
        .assert()
        .success()
        .stdout(predicate::str::contains("Removing 0 package(s)"));
}

#[test]
fn test_cli_undo_help() {
    let env = TestEnv::new();
    env.cmd()
        .args(["undo", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Undo an operation"));
}

#[test]
fn test_cli_undo_invalid_id() {
    let env = TestEnv::new();
    env.cmd().args(["undo", "invalid"]).assert().failure();
}

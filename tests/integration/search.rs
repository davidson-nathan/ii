use crate::common::TestEnv;
use predicates::prelude::*;

#[test]
fn test_cli_search_help() {
    let env = TestEnv::new();
    env.cmd()
        .args(["search", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Search for a package"));
}

#[test]
fn test_cli_search_requires_package() {
    let env = TestEnv::new();
    env.cmd().arg("search").assert().failure();
}

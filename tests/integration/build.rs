use crate::common::TestEnv;
use predicates::prelude::*;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_cli_build_help() {
    let env = TestEnv::new();
    env.cmd()
        .args(["build", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Build a package from source"));
}

#[test]
fn test_cli_build_requires_path() {
    let env = TestEnv::new();
    env.cmd().arg("build").assert().failure();
}

#[test]
fn test_cli_build_nonexistent_path() {
    let env = TestEnv::new();
    env.cmd()
        .args(["build", "/nonexistent/path"])
        .assert()
        .failure();
}

#[test]
fn test_cli_build_path_without_pkgbuild() {
    let env = TestEnv::new();
    let temp = tempdir().unwrap();

    fs::create_dir_all(temp.path().join("src")).unwrap();

    env.cmd().arg("build").arg(temp.path()).assert().failure();
}

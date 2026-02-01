//! Integration tests for the install command

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;
use std::path::Path;

#[test]
fn test_cli_install_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("install").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Install one or more packages"));
}

#[test]
fn test_cli_install_single_package() {
    // This test verifies that the install command accepts a single package argument
    // Note: The actual installation would require root and a working package manager
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("install")
        .arg("nonexistent-package-test")
        .assert()
        .failure(); // Should fail as package doesn't exist
}

#[test]
fn test_cli_install_multiple_packages() {
    // This test verifies that the install command accepts multiple package arguments
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("install")
        .arg("pkg1")
        .arg("pkg2")
        .arg("pkg3")
        .assert()
        .failure(); // Should fail as packages don't exist
}

#[test]
fn test_cli_install_empty_args() {
    // Test that install with no packages shows help or error
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("install")
        .assert()
        .failure();
}

#[test]
fn test_cli_install_version_flag() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("ii v"));
}

#[test]
fn test_cli_install_ri_command() {
    // Test refresh and install combined command
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("ri")
        .arg("vim")
        .assert()
        .failure(); // Should fail as package may not be needed
}

#[test]
fn test_cli_install_ri_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("ri").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Refresh and install"));
}

#[test]
fn test_cli_search_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("search").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Search for a package"));
}

#[test]
fn test_cli_build_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("build").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Build a package from source"));
}

#[test]
fn test_cli_install_unknown_subcommand() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("install")
        .arg("somepackage")
        .arg("unknownflag")
        .assert()
        .failure();
}

#[test]
fn test_cli_version_output() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("version")
        .assert()
        .success()
        .stdout(predicate::str::contains("Install It"));
}

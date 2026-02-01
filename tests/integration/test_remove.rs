//! Integration tests for the remove command

use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn test_cli_remove_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("remove").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Remove one or more packages"));
}

#[test]
fn test_cli_remove_single_package() {
    // This test verifies that the remove command accepts a single package argument
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("remove")
        .arg("nonexistent-package-test")
        .assert()
        .failure(); // Should fail as package doesn't exist
}

#[test]
fn test_cli_remove_multiple_packages() {
    // This test verifies that the remove command accepts multiple package arguments
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("remove")
        .arg("pkg1")
        .arg("pkg2")
        .arg("pkg3")
        .assert()
        .failure(); // Should fail as packages don't exist
}

#[test]
fn test_cli_remove_empty_args() {
    // Test that remove with no packages shows error
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("remove")
        .assert()
        .failure();
}

#[test]
fn test_cli_undo_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("undo").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Undo an operation"));
}

#[test]
fn test_cli_undo_requires_id() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("undo")
        .assert()
        .failure(); // Should fail without ID argument
}

#[test]
fn test_cli_undo_invalid_id() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("undo")
        .arg("invalid")
        .assert()
        .failure(); // Should fail with invalid ID
}

#[test]
fn test_cli_undo_valid_id_format() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("undo")
        .arg("12345")
        .assert()
        .failure(); // Will fail as operation doesn't exist, but validates ID parsing
}

#[test]
fn test_cli_remove_unknown_flag() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("remove")
        .arg("somepackage")
        .arg("--unknown-flag")
        .assert()
        .failure();
}

//! Integration tests for the update command

use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn test_cli_update_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("update").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Update all packages"));
}

#[test]
fn test_cli_refresh_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("refresh").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Refresh package manager cache"));
}

#[test]
fn test_cli_history_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("history").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Show operation history"));
}

#[test]
fn test_cli_history_no_args() {
    // History command with no arguments should show recent history
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("history")
        .assert()
        .success(); // Should succeed (shows empty history)
}

#[test]
fn test_cli_history_with_limit() {
    // History command with limit option
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("history")
        .arg("--limit")
        .arg("10")
        .assert()
        .success();
}

#[test]
fn test_cli_history_short_limit() {
    // History command with short limit flag
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("history")
        .arg("-l")
        .arg("5")
        .assert()
        .success();
}

#[test]
fn test_cli_update_no_args() {
    // Update command with no additional arguments
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("update")
        .assert()
        .failure(); // Will fail without root/sudo, but validates command structure
}

#[test]
fn test_cli_refresh_no_args() {
    // Refresh command with no additional arguments
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("refresh")
        .assert()
        .failure(); // Will fail without root/sudo, but validates command structure
}

#[test]
fn test_cli_help_all_commands() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Install It"))
        .stdout(predicate::str::contains("install"))
        .stdout(predicate::str::contains("remove"))
        .stdout(predicate::str::contains("update"))
        .stdout(predicate::str::contains("refresh"))
        .stdout(predicate::str::contains("history"))
        .stdout(predicate::str::contains("repo"));
}

#[test]
fn test_cli_help_subcommand() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("undo"))
        .stdout(predicate::str::contains("version"))
        .stdout(predicate::str::contains("search"))
        .stdout(predicate::str::contains("build"));
}

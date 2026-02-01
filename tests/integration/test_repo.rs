//! Integration tests for repository management

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_cli_repo_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("repo").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Repository management"));
}

#[test]
fn test_cli_repo_add_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("repo").arg("add").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Add a repository"));
}

#[test]
fn test_cli_repo_list_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("repo").arg("list").arg("--help")
        .assert()
        .success();
}

#[test]
fn test_cli_repo_remove_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("repo").arg("remove").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Remove a repository"));
}

#[test]
fn test_cli_repo_add_deb() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("ii");
    fs::create_dir_all(&config_dir).unwrap();

    // Set custom config directory
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.env("XDG_CONFIG_HOME", temp.path())
        .arg("repo")
        .arg("add")
        .arg("deb")
        .arg("test-deb-repo")
        .arg("http://example.com/debian")
        .assert()
        .success();
}

#[test]
fn test_cli_repo_add_rpm() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("ii");
    fs::create_dir_all(&config_dir).unwrap();

    // Set custom config directory
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.env("XDG_CONFIG_HOME", temp.path())
        .arg("repo")
        .arg("add")
        .arg("rpm")
        .arg("test-rpm-repo")
        .arg("http://example.com/fedora")
        .assert()
        .success();
}

#[test]
fn test_cli_repo_add_tarball() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("ii");
    fs::create_dir_all(&config_dir).unwrap();

    // Set custom config directory
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.env("XDG_CONFIG_HOME", temp.path())
        .arg("repo")
        .arg("add")
        .arg("tarball")
        .arg("test-tarball-repo")
        .arg("http://example.com/tarballs")
        .assert()
        .success();
}

#[test]
fn test_cli_repo_add_with_dist() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("ii");
    fs::create_dir_all(&config_dir).unwrap();

    // Set custom config directory with dist option
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.env("XDG_CONFIG_HOME", temp.path())
        .arg("repo")
        .arg("add")
        .arg("deb")
        .arg("test-ubuntu-repo")
        .arg("http://archive.ubuntu.com/ubuntu")
        .arg("--dist")
        .arg("jammy")
        .assert()
        .success();
}

#[test]
fn test_cli_repo_add_with_component() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("ii");
    fs::create_dir_all(&config_dir).unwrap();

    // Set custom config directory with component option
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.env("XDG_CONFIG_HOME", temp.path())
        .arg("repo")
        .arg("add")
        .arg("deb")
        .arg("test-repo")
        .arg("http://example.com/debian")
        .arg("--component")
        .arg("universe")
        .assert()
        .success();
}

#[test]
fn test_cli_repo_list() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("ii");
    fs::create_dir_all(&config_dir).unwrap();

    // List repositories (should be empty initially)
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.env("XDG_CONFIG_HOME", temp.path())
        .arg("repo")
        .arg("list")
        .assert()
        .success();
}

#[test]
fn test_cli_repo_remove() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("ii");
    fs::create_dir_all(&config_dir).unwrap();

    // Add a repository first
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.env("XDG_CONFIG_HOME", temp.path())
        .arg("repo")
        .arg("add")
        .arg("deb")
        .arg("to-remove")
        .arg("http://example.com")
        .assert()
        .success();

    // Remove the repository
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.env("XDG_CONFIG_HOME", temp.path())
        .arg("repo")
        .arg("remove")
        .arg("to-remove")
        .assert()
        .success();
}

#[test]
fn test_cli_repo_remove_nonexistent() {
    let temp = tempdir().unwrap();
    let config_dir = temp.path().join("ii");
    fs::create_dir_all(&config_dir).unwrap();

    // Try to remove a non-existent repository
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.env("XDG_CONFIG_HOME", temp.path())
        .arg("repo")
        .arg("remove")
        .arg("nonexistent-repo")
        .assert()
        .failure();
}

#[test]
fn test_cli_repo_add_requires_name() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("repo")
        .arg("add")
        .arg("deb")
        .assert()
        .failure(); // Missing name and url
}

#[test]
fn test_cli_repo_add_requires_url() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("repo")
        .arg("add")
        .arg("deb")
        .arg("test-repo")
        .assert()
        .failure(); // Missing url
}

#[test]
fn test_cli_repo_unknown_type() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("repo")
        .arg("add")
        .arg("unknown-type")
        .arg("test-repo")
        .arg("http://example.com")
        .assert()
        .failure();
}

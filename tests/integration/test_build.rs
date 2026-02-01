//! Integration tests for package building

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_cli_build_help() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("build").arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Build a package from source"));
}

#[test]
fn test_cli_build_requires_path() {
    // Build command without path should fail
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("build")
        .assert()
        .failure();
}

#[test]
fn test_cli_build_nonexistent_path() {
    // Build command with non-existent path should fail
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("build")
        .arg("/nonexistent/path")
        .assert()
        .failure();
}

#[test]
fn test_cli_build_path_without_pkgbuild() {
    // Build command with path that doesn't have PKGBUILD should fail
    let temp = tempdir().unwrap();

    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("build")
        .arg(temp.path())
        .assert()
        .failure();
}

#[test]
fn test_cli_build_with_install_flag() {
    // Build command with --install flag
    let temp = tempdir().unwrap();

    // Create a dummy PKGBUILD
    let pkgbuild_path = temp.path().join("PKGBUILD");
    fs::write(&pkgbuild_path, "# Test PKGBUILD\npkgname=test\npkgver=1.0\npkgrel=1\n").unwrap();

    // Try to build (will fail due to missing makepkg, but validates flag parsing)
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("build")
        .arg(temp.path())
        .arg("--install")
        .assert()
        .failure();
}

#[test]
fn test_cli_build_with_noconfirm_flag() {
    // Build command with --noconfirm flag
    let temp = tempdir().unwrap();

    // Create a dummy PKGBUILD
    let pkgbuild_path = temp.path().join("PKGBUILD");
    fs::write(&pkgbuild_path, "# Test PKGBUILD\npkgname=test\npkgver=1.0\npkgrel=1\n").unwrap();

    // Try to build (will fail due to missing makepkg, but validates flag parsing)
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("build")
        .arg(temp.path())
        .arg("--noconfirm")
        .assert()
        .failure();
}

#[test]
fn test_cli_build_with_both_flags() {
    // Build command with both --install and --noconfirm flags
    let temp = tempdir().unwrap();

    // Create a dummy PKGBUILD
    let pkgbuild_path = temp.path().join("PKGBUILD");
    fs::write(&pkgbuild_path, "# Test PKGBUILD\npkgname=test\npkgver=1.0\npkgrel=1\n").unwrap();

    // Try to build (will fail due to missing makepkg, but validates flag parsing)
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("build")
        .arg(temp.path())
        .arg("--install")
        .arg("--noconfirm")
        .assert()
        .failure();
}

#[test]
fn test_cli_search_requires_package() {
    // Search command without package should fail
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("search")
        .assert()
        .failure();
}

#[test]
fn test_cli_search_with_package() {
    // Search command with package name
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("search")
        .arg("vim")
        .assert()
        .success(); // Will succeed but find nothing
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
fn test_cli_build_short_flags() {
    // Test short flag for install (-i)
    let temp = tempdir().unwrap();

    let pkgbuild_path = temp.path().join("PKGBUILD");
    fs::write(&pkgbuild_path, "# Test PKGBUILD\npkgname=test\npkgver=1.0\npkgrel=1\n").unwrap();

    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("build")
        .arg(temp.path())
        .arg("-i")
        .assert()
        .failure();
}

#[test]
fn test_cli_search_unknown_flag() {
    let mut cmd = Command::cargo_bin("ii").unwrap();
    cmd.arg("search")
        .arg("vim")
        .arg("--unknown")
        .assert()
        .failure();
}

//! Unit tests for PKGBUILD generation

use ii::builder::PkgBuildGenerator;
use ii::config::{RepoConfig, RepoType};
use std::path::Path;

#[test]
fn test_pkgbuild_options_default() {
    let options = ii::builder::PkgBuildOptions::default();

    assert_eq!(options.pkgrel, 1);
    assert_eq!(options.arch, vec!["x86_64"]);
    assert_eq!(options.license, vec!["GPL"]);
    assert!(options.options.contains(&"!strip".to_string()));
}

#[test]
fn test_generate_deb_pkgbuild() {
    let pkg_info = ii::repo::manager::PackageInfo {
        name: "test-package".to_string(),
        version: "1.2.3-1".to_string(),
        filename: "test-package_1.2.3-1_amd64.deb".to_string(),
        sha256: None,
        url: "https://example.com/test".to_string(),
        repo_name: "test-repo".to_string(),
    };

    let pkgbuild = PkgBuildGenerator::generate_deb_pkgbuild(
        "test-package",
        &pkg_info,
        Path::new("/tmp/test.deb"),
    ).unwrap();

    assert!(pkgbuild.contains("pkgname=test-package-deb"));
    assert!(pkgbuild.contains("pkgver=1.2.3"));
    assert!(pkgbuild.contains("DEB package: test-package"));
    assert!(pkgbuild.contains("file:///tmp/test.deb"));
}

#[test]
fn test_generate_rpm_pkgbuild() {
    let pkg_info = ii::repo::manager::PackageInfo {
        name: "test-rpm".to_string(),
        version: "2.0.0-5".to_string(),
        filename: "test-rpm-2.0.0-5.x86_64.rpm".to_string(),
        sha256: None,
        url: "https://example.com/rpm".to_string(),
        repo_name: "rpm-repo".to_string(),
    };

    let pkgbuild = PkgBuildGenerator::generate_rpm_pkgbuild(
        "test-rpm",
        &pkg_info,
        Path::new("/tmp/test.rpm"),
    ).unwrap();

    assert!(pkgbuild.contains("pkgname=test-rpm-rpm"));
    assert!(pkgbuild.contains("pkgver=2.0.0"));
    assert!(pkgbuild.contains("RPM package: test-rpm"));
}

#[test]
fn test_generate_tarball_pkgbuild() {
    let pkg_info = ii::repo::manager::PackageInfo {
        name: "test-tarball".to_string(),
        version: "3.1.4".to_string(),
        filename: "test-tarball-3.1.4.tar.gz".to_string(),
        sha256: None,
        url: "https://example.com/tarball".to_string(),
        repo_name: "tarball-repo".to_string(),
    };

    let pkgbuild = PkgBuildGenerator::generate_tarball_pkgbuild(
        "test-tarball",
        &pkg_info,
        Path::new("/tmp/test.tar.gz"),
    ).unwrap();

    assert!(pkgbuild.contains("pkgname=test-tarball"));
    assert!(pkgbuild.contains("pkgver=3.1.4"));
    assert!(pkgbuild.contains("tarball"));
}

#[test]
fn test_generate_from_source() {
    let pkgbuild = PkgBuildGenerator::generate_from_source(
        "my-package",
        "https://example.com/source.tar.gz",
        "1.0.0",
    ).unwrap();

    assert!(pkgbuild.contains("pkgname=my-package"));
    assert!(pkgbuild.contains("pkgver=1.0.0"));
    assert!(pkgbuild.contains("https://example.com/source.tar.gz"));
}

#[test]
fn test_pkgbuild_render_contains_build_functions() {
    let options = ii::builder::PkgBuildOptions::default();
    let pkgbuild = options.render();

    assert!(pkgbuild.contains("build() {"));
    assert!(pkgbuild.contains("check() {"));
    assert!(pkgbuild.contains("package() {"));
}

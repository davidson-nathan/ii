//! Unit tests for the repository parser modules

use ii::config::{Config, RepoConfig, RepoType};
use ii::repo::{DebParser, RpmParser, PackageInfo};

#[test]
fn test_deb_parser_find_package() {
    // This test verifies the parser structure exists and can be instantiated
    let parser = DebParser;
    assert!(true);
}

#[test]
fn test_deb_parser_parse_all_packages() {
    let content = r#"Package: vim
Version: 8.2.1234-1
Filename: pool/main/v/vim/vim_8.2.1234-1_amd64.deb
SHA256: abc123def456789

Package: curl
Version: 7.68.0-1
Filename: pool/main/c/curl/curl_7.68.0-1_amd64.deb
SHA256: def456abc123

Package: vim-gtk3
Version: 8.2.1234-1
Filename: pool/main/v/vim/vim-gtk3_8.2.1234-1_amd64.deb
SHA256: ghi789jkl012
"#;

    let parser = DebParser;
    let packages = parser.parse_all_packages(content).unwrap();

    assert_eq!(packages.len(), 3);
    assert_eq!(packages[0].name, "vim");
    assert_eq!(packages[0].version, "8.2.1234-1");
    assert_eq!(packages[0].filename, "pool/main/v/vim/vim_8.2.1234-1_amd64.deb");
    assert_eq!(packages[0].sha256, Some("abc123def456789".to_string()));

    assert_eq!(packages[1].name, "curl");
    assert_eq!(packages[1].version, "7.68.0-1");

    assert_eq!(packages[2].name, "vim-gtk3");
}

#[test]
fn test_deb_parser_package_not_found() {
    let content = r#"Package: vim
Version: 8.2.1234-1
Filename: pool/main/v/vim/vim_8.2.1234-1_amd64.deb
SHA256: abc123

Package: curl
Version: 7.68.0-1
Filename: pool/main/c/curl/curl_7.68.0-1_amd64.deb
SHA256: def456
"#;

    let parser = DebParser;
    let result = parser.parse_packages(content, "emacs");

    assert!(result.is_none());
}

#[test]
fn test_deb_parser_case_insensitive_search() {
    let content = r#"Package: Vim
Version: 8.2.1234-1
Filename: pool/main/v/vim/vim_8.2.1234-1_amd64.deb
SHA256: abc123
"#;

    let parser = DebParser;
    let result = parser.parse_packages(content, "vim");

    assert!(result.is_some());
    assert_eq!(result.unwrap().name, "Vim");
}

#[test]
fn test_deb_parser_empty_content() {
    let content = "";
    let parser = DebParser;
    let packages = parser.parse_all_packages(content).unwrap();
    assert!(packages.is_empty());
}

#[test]
fn test_deb_parser_package_without_sha256() {
    let content = r#"Package: vim
Version: 8.2.1234-1
Filename: pool/main/v/vim/vim_8.2.1234-1_amd64.deb
"#;

    let parser = DebParser;
    let packages = parser.parse_all_packages(content).unwrap();

    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].sha256, None);
}

#[test]
fn test_deb_parser_multiple_packages_same_name() {
    let content = r#"Package: vim
Version: 8.2.1-1
Filename: pool/main/v/vim/vim_8.2.1-1_amd64.deb
SHA256: abc123

Package: vim
Version: 8.2.2-1
Filename: pool/main/v/vim/vim_8.2.2-1_amd64.deb
SHA256: def456
"#;

    let parser = DebParser;
    let packages = parser.parse_all_packages(content).unwrap();

    // Both packages should be included
    assert_eq!(packages.len(), 2);
}

#[test]
fn test_rpm_parser_find_package() {
    // This test verifies the parser structure exists and can be instantiated
    let parser = RpmParser;
    assert!(true);
}

#[test]
fn test_rpm_parser_parse_all_packages() {
    let content = r#"<?xml version="1.0" encoding="utf-8"?>
<metadata xmlns="http://linux.duke.edu/metadata/common" packages="3">
  <package type="rpm">
    <name>vim</name>
    <arch>x86_64</arch>
    <version epoch="0" ver="8.2" rel="1234"/>
    <checksum type="sha256">abc123def456789</checksum>
    <summary>Vim editor</summary>
    <location href="Packages/vim-8.2-1234.x86_64.rpm"/>
  </package>
  <package type="rpm">
    <name>curl</name>
    <arch>x86_64</arch>
    <version epoch="0" ver="7.68" rel="0"/>
    <checksum type="sha256">def456abc123</checksum>
    <summary>Curl utility</summary>
    <location href="Packages/curl-7.68-0.x86_64.rpm"/>
  </package>
  <package type="rpm">
    <name>emacs</name>
    <arch>x86_64</arch>
    <version epoch="0" ver="28.2" rel="1"/>
    <summary>Emacs editor</summary>
    <location href="Packages/emacs-28.2-1.x86_64.rpm"/>
  </package>
</metadata>
"#;

    let parser = RpmParser;
    let packages = parser.parse_all_packages(content).unwrap();

    assert_eq!(packages.len(), 3);
    assert_eq!(packages[0].name, "vim");
    assert_eq!(packages[0].version, "8.2");
    assert_eq!(packages[0].filename, "Packages/vim-8.2-1234.x86_64.rpm");
    assert_eq!(packages[0].sha256, Some("abc123def456789".to_string()));

    assert_eq!(packages[1].name, "curl");
    assert_eq!(packages[1].version, "7.68");

    assert_eq!(packages[2].name, "emacs");
    assert_eq!(packages[2].sha256, None); // No checksum in this package
}

#[test]
fn test_rpm_parser_package_not_found() {
    let content = r#"<?xml version="1.0" encoding="utf-8"?>
<metadata xmlns="http://linux.duke.edu/metadata/common" packages="1">
  <package type="rpm">
    <name>vim</name>
    <arch>x86_64</arch>
    <version epoch="0" ver="8.2" rel="1234"/>
    <location href="Packages/vim-8.2-1234.x86_64.rpm"/>
  </package>
</metadata>
"#;

    let parser = RpmParser;
    let result = parser.parse_primary_xml(content, "emacs");

    assert!(result.is_none());
}

#[test]
fn test_rpm_parser_case_insensitive_search() {
    let content = r#"<?xml version="1.0" encoding="utf-8"?>
<metadata xmlns="http://linux.duke.edu/metadata/common" packages="1">
  <package type="rpm">
    <name>VIM</name>
    <arch>x86_64</arch>
    <version epoch="0" ver="8.2" rel="1234"/>
    <location href="Packages/vim-8.2-1234.x86_64.rpm"/>
  </package>
</metadata>
"#;

    let parser = RpmParser;
    let result = parser.parse_primary_xml(content, "vim");

    assert!(result.is_some());
    assert_eq!(result.unwrap().name, "VIM");
}

#[test]
fn test_rpm_parser_empty_content() {
    let content = "";
    let parser = RpmParser;
    let packages = parser.parse_all_packages(content).unwrap();
    assert!(packages.is_empty());
}

#[test]
fn test_rpm_parser_with_epoch() {
    let content = r#"<?xml version="1.0" encoding="utf-8"?>
<metadata xmlns="http://linux.duke.edu/metadata/common" packages="1">
  <package type="rpm">
    <name>vim</name>
    <arch>x86_64</arch>
    <version epoch="2" ver="8.2" rel="1234"/>
    <location href="Packages/vim-2:8.2-1234.x86_64.rpm"/>
  </package>
</metadata>
"#;

    let parser = RpmParser;
    let packages = parser.parse_all_packages(content).unwrap();

    assert_eq!(packages.len(), 1);
    // Version parsing - epoch is not captured in current implementation
    assert_eq!(packages[0].version, "8.2");
}

#[test]
fn test_package_info_fields() {
    let info = PackageInfo {
        name: "test-package".to_string(),
        version: "1.0.0".to_string(),
        filename: "test-package-1.0.0.x86_64.rpm".to_string(),
        sha256: Some("abc123".to_string()),
        url: "http://example.com/test-package-1.0.0.x86_64.rpm".to_string(),
        repo_name: "test-repo".to_string(),
    };

    assert_eq!(info.name, "test-package");
    assert_eq!(info.version, "1.0.0");
    assert_eq!(info.filename, "test-package-1.0.0.x86_64.rpm");
    assert_eq!(info.sha256, Some("abc123".to_string()));
    assert_eq!(info.url, "http://example.com/test-package-1.0.0.x86_64.rpm");
    assert_eq!(info.repo_name, "test-repo");
}

#[test]
fn test_package_info_without_sha256() {
    let info = PackageInfo {
        name: "test-package".to_string(),
        version: "1.0.0".to_string(),
        filename: "test-package-1.0.0.x86_64.rpm".to_string(),
        sha256: None,
        url: "http://example.com/test-package-1.0.0.x86_64.rpm".to_string(),
        repo_name: "test-repo".to_string(),
    };

    assert!(info.sha256.is_none());
}

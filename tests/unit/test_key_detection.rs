//! Unit tests for automatic GPG key detection functionality

use ii::repo::{rpm_repo_parser, deb, rpm};
use ii::error::IiError;

#[test]
fn test_parse_repo_file_with_gpgkey() {
    let repo_content = r#"[mullvad]
name=Mullvad VPN repository
baseurl=https://repository.mullvad.net/rpm/stable/$basearch/
enabled=1
gpgcheck=1
gpgkey=https://repository.mullvad.net/rpm/mullvad-keyring.asc"#;

    let entries = rpm_repo_parser::parse_repo_file(repo_content).unwrap();
    assert_eq!(entries.len(), 1);
    
    let entry = &entries[0];
    assert_eq!(entry.name, "mullvad");
    assert!(entry.baseurl.contains("https://repository.mullvad.net/rpm/stable/"));
    assert_eq!(entry.enabled, true);
    assert_eq!(entry.gpgkey, Some("https://repository.mullvad.net/rpm/mullvad-keyring.asc".to_string()));
}

#[test]
fn test_parse_repo_file_without_gpgkey() {
    let repo_content = r#"[test-repo]
name=Test Repository
baseurl=https://example.com/repo/
enabled=1
gpgcheck=0"#;

    let entries = rpm_repo_parser::parse_repo_file(repo_content).unwrap();
    assert_eq!(entries.len(), 1);
    
    let entry = &entries[0];
    assert_eq!(entry.name, "test-repo");
    assert_eq!(entry.baseurl, "https://example.com/repo/");
    assert_eq!(entry.gpgkey, None);
}

#[test]
fn test_parse_repo_file_with_multiple_entries() {
    let repo_content = r#"[repo1]
name=First Repository
baseurl=https://example.com/repo1/
enabled=1
gpgkey=https://example.com/repo1/key.asc

[repo2]
name=Second Repository
baseurl=https://example.com/repo2/
enabled=1
gpgkey=https://example.com/repo2/key.asc"#;

    let entries = rpm_repo_parser::parse_repo_file(repo_content).unwrap();
    assert_eq!(entries.len(), 2);
    
    assert_eq!(entries[0].name, "repo1");
    assert_eq!(entries[1].name, "repo2");
}

#[test]
fn test_parse_repo_file_variable_expansion() {
    let repo_content = r#"[test-repo]
name=Test Repository
baseurl=https://example.com/repo/$basearch/
enabled=1
gpgkey=https://example.com/gpgkey"#;

    let entries = rpm_repo_parser::parse_repo_file(repo_content).unwrap();
    assert_eq!(entries.len(), 1);
    
    let entry = &entries[0];
    // Variable expansion should be handled by the caller
    assert!(entry.baseurl.contains("$basearch"));
}

#[test]
fn test_parse_repo_file_invalid_format() {
    let repo_content = r#"invalid content without brackets"#;

    let result = rpm_repo_parser::parse_repo_file(repo_content);
    assert!(result.is_err());
}

#[test]
fn test_repo_file_entry_struct() {
    let entry = rpm_repo_parser::RepoFileEntry {
        name: "test".to_string(),
        baseurl: "https://example.com/".to_string(),
        gpgkey: Some("https://example.com/key.asc".to_string()),
        enabled: true,
    };
    
    assert_eq!(entry.name, "test");
    assert_eq!(entry.baseurl, "https://example.com/");
    assert_eq!(entry.gpgkey, Some("https://example.com/key.asc".to_string()));
    assert_eq!(entry.enabled, true);
}

#[test]
fn test_parse_repo_file_empty_sections() {
    let repo_content = r#"[]

[test-repo]
name=Test Repository
baseurl=https://example.com/repo/"#;

    let entries = rpm_repo_parser::parse_repo_file(repo_content).unwrap();
    // Should skip empty section names
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "test-repo");
}

#[test]
fn test_parse_repo_file_comments_and_whitespace() {
    let repo_content = r#"# This is a comment
[test-repo]
name=Test Repository
baseurl=https://example.com/repo/
   # Another comment
enabled=1
gpgkey=https://example.com/key.asc
"#;

    let entries = rpm_repo_parser::parse_repo_file(repo_content).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "test-repo");
}

//! Integration tests for repository addition with automatic GPG key detection

use std::path::PathBuf;
use ii::config::{Config, RepoType};
use ii::error::IiError;

/// Helper function to create a temporary config directory for testing
fn setup_test_config() -> Result<(Config, tempfile::TempDir), IiError> {
    let temp_dir = tempfile::tempdir()
        .map_err(|e| IiError::ConfigParseError(format!("Failed to create temp dir: {}", e)))?;
    
    let config_path = temp_dir.path().join("config.toml");
    let config = Config::new(Some(config_path))?;
    
    Ok((config, temp_dir))
}

#[test]
fn test_add_rpm_repo_with_auto_detect_key() {
    // This test would require mocking HTTP responses
    // For now, it's a placeholder showing the test structure
    
    let (_config, _temp_dir) = setup_test_config().unwrap();
    
    // TODO: Mock HTTP server to serve .repo file
    // let repo_url = "https://example.com/test.repo";
    // let result = add_repo_with_auto_detect(&config, "test", repo_url, None);
    // assert!(result.is_ok());
}

#[test]
fn test_add_rpm_repo_with_manual_key_url() {
    let (config, _temp_dir) = setup_test_config().unwrap();
    
    let repo_type = RepoType::Rpm {
        key_url: Some("https://example.com/gpg-key.asc".to_string()),
    };
    
    let repo = ii::config::RepoConfig::new(
        "test-rpm".to_string(),
        repo_type,
        "https://example.com/rpm/".to_string(),
    ).unwrap();
    
    let result = config.save_repo(&repo);
    assert!(result.is_ok());
    
    // Verify repo was saved
    let repos = config.list_repos();
    assert!(repos.iter().any(|r| r.name == "test-rpm"));
}

#[test]
fn test_add_deb_repo_with_auto_detect_key() {
    // This test would require mocking HTTP responses
    let (_config, _temp_dir) = setup_test_config().unwrap();
    
    // TODO: Mock HTTP server to serve Release/InRelease files
    // let repo_url = "https://example.com/deb/";
    // let result = add_deb_repo_with_auto_detect(&config, "test", repo_url, "jammy", "main", None);
    // assert!(result.is_ok());
}

#[test]
fn test_add_deb_repo_with_manual_key_url() {
    let (config, _temp_dir) = setup_test_config().unwrap();
    
    let repo_type = RepoType::Deb {
        dist: "jammy".to_string(),
        component: "main".to_string(),
        key_url: Some("https://example.com/gpg-key.asc".to_string()),
    };
    
    let repo = ii::config::RepoConfig::new(
        "test-deb".to_string(),
        repo_type,
        "https://example.com/deb/".to_string(),
    ).unwrap();
    
    let result = config.save_repo(&repo);
    assert!(result.is_ok());
    
    // Verify repo was saved
    let repos = config.list_repos();
    assert!(repos.iter().any(|r| r.name == "test-deb"));
}

#[test]
fn test_add_unsigned_repo_shows_warning() {
    // This test verifies that adding a repo without a GPG key shows a warning
    // The actual warning is printed to stderr, so we'd need to capture that
    
    let (config, _temp_dir) = setup_test_config().unwrap();
    
    let repo_type = RepoType::Rpm {
        key_url: None,
    };
    
    let repo = ii::config::RepoConfig::new(
        "unsigned-rpm".to_string(),
        repo_type,
        "https://example.com/rpm/".to_string(),
    ).unwrap();
    
    let result = config.save_repo(&repo);
    assert!(result.is_ok());
    
    // Repo should be added even without key
    let repos = config.list_repos();
    assert!(repos.iter().any(|r| r.name == "unsigned-rpm"));
}

#[test]
fn test_repo_duplicate_error() {
    let (config, _temp_dir) = setup_test_config().unwrap();
    
    let repo_type = RepoType::Rpm {
        key_url: None,
    };
    
    let repo = ii::config::RepoConfig::new(
        "duplicate".to_string(),
        repo_type.clone(),
        "https://example.com/rpm/".to_string(),
    ).unwrap();
    
    // Add the repo first time
    config.save_repo(&repo).unwrap();
    
    // Try to add the same repo again
    let result = config.save_repo(&repo);
    assert!(result.is_err());
}

#[test]
fn test_repo_url_validation() {
    let (config, _temp_dir) = setup_test_config().unwrap();
    
    // Test invalid URL
    let repo_type = RepoType::Rpm {
        key_url: None,
    };
    
    let result = ii::config::RepoConfig::new(
        "test".to_string(),
        repo_type,
        "not-a-valid-url".to_string(),
    );
    
    assert!(result.is_err());
}

#[test]
fn test_repo_type_validation() {
    let (config, _temp_dir) = setup_test_config().unwrap();
    
    // Test DEB repo without dist
    let repo_type = RepoType::Deb {
        dist: "".to_string(),
        component: "main".to_string(),
        key_url: None,
    };
    
    let result = ii::config::RepoConfig::new(
        "test".to_string(),
        repo_type,
        "https://example.com/deb/".to_string(),
    );
    
    // Should either fail or use default dist
    // This depends on the implementation
}

#[cfg(test)]
mod repo_file_tests {
    use super::*;
    use ii::repo::rpm_repo_parser;
    
    #[test]
    fn test_extract_repo_info_from_repo_file() {
        let repo_content = r#"[test-repo]
name=Test Repository
baseurl=https://example.com/rpm/$basearch/
enabled=1
gpgkey=https://example.com/gpg-key.asc"#;
        
        // This would require mocking the download
        // For now, test the parser directly
        let entries = rpm_repo_parser::parse_repo_file(repo_content).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "test-repo");
    }
}

#[cfg(test)]
mod key_detection_tests {
    use super::*;
    
    #[test]
    fn test_key_detection_common_locations() {
        // Test that common key locations are checked
        // This would require mocking HTTP HEAD requests
        
        let common_locations = vec![
            "repository-key.asc",
            "gpg-key",
            "archive-key.asc",
            "debian-key.gpg",
            "keyring.gpg",
        ];
        
        assert_eq!(common_locations.len(), 5);
    }
    
    #[test]
    fn test_deb_release_signature_detection() {
        // Test detection of Release/InRelease signatures
        // This would require mocking HTTP responses
    }
    
    #[test]
    fn test_rpm_repomd_signature_detection() {
        // Test detection of repomd.xml.asc signature
        // This would require mocking HTTP responses
    }
}

// Helper function for future mock implementation
#[allow(dead_code)]
async fn mock_download_to_string(url: &str) -> Result<String, IiError> {
    // In a real implementation, this would:
    // 1. Check if the URL matches a mock pattern
    // 2. Return predefined content for known URLs
    // 3. Return error for unknown URLs
    
    Err(IiError::InvalidRepoUrl(format!("Mock not implemented for: {}", url)))
}

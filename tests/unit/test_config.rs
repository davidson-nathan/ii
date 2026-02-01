//! Unit tests for configuration management

use ii::{Config, ConfigMode, LoadingAnimation, RepoConfig, RepoType};
use std::path::PathBuf;
use tempfile::TempDir;

#[test]
fn test_user_config_paths() {
    // Test that Config creates expected user directory structure
    let config = Config::new().unwrap();

    // User config should be in ~/.config/ii
    assert!(config.root_dir.ends_with(".config/ii") || config.root_dir.ends_with("config/ii"));
    assert!(config.repos_dir.ends_with("repos"));
    assert!(config.cache_dir.ends_with(".cache/ii") || config.cache_dir.ends_with("cache/ii"));
    assert!(config.keys_dir.ends_with("keys"));
    assert!(config.db_path.ends_with("ii.db"));
    assert!(config.build_root.ends_with("build"));
    assert_eq!(config.mode, ConfigMode::User);
}

#[test]
fn test_system_config_paths() {
    // Test that Config creates expected system directory structure
    let config = Config::system().unwrap();

    // System config should be in /etc/ii
    assert_eq!(config.root_dir, PathBuf::from("/etc/ii"));
    assert_eq!(config.repos_dir, PathBuf::from("/etc/ii/repos"));
    assert_eq!(config.cache_dir, PathBuf::from("/var/cache/ii"));
    assert_eq!(config.keys_dir, PathBuf::from("/etc/ii/keys"));
    assert_eq!(config.db_path, PathBuf::from("/var/lib/ii/ii.db"));
    assert_eq!(config.log_path, PathBuf::from("/var/log/ii/ii.log"));
    assert_eq!(config.build_root, PathBuf::from("/etc/ii/build"));
    assert_eq!(config.mode, ConfigMode::System);
}

#[test]
fn test_config_with_mode() {
    // Test Config::with_mode with both modes
    let user_config = Config::with_mode(ConfigMode::User).unwrap();
    assert_eq!(user_config.mode, ConfigMode::User);

    let system_config = Config::with_mode(ConfigMode::System).unwrap();
    assert_eq!(system_config.mode, ConfigMode::System);
}

#[test]
fn test_user_directories_creation() {
    // Test that user directories are created with correct permissions
    let temp_dir = TempDir::new().unwrap();
    let config_path = temp_dir.path().join("config");
    let cache_path = temp_dir.path().join("cache");
    let data_path = temp_dir.path().join("data");

    // Create a custom config for testing
    let config = Config {
        root_dir: config_path.clone(),
        repos_dir: config_path.join("repos"),
        cache_dir: cache_path.clone(),
        keys_dir: config_path.join("keys"),
        db_path: data_path.join("ii.db"),
        log_path: config_path.join("ii.log"),
        build_root: config_path.join("build"),
        loading_animation: LoadingAnimation::Random,
        dry_run: false,
        mode: ConfigMode::User,
    };

    config.ensure_directories().unwrap();

    // Check that directories were created
    assert!(config.root_dir.exists());
    assert!(config.repos_dir.exists());
    assert!(config.cache_dir.exists());
    assert!(config.keys_dir.exists());
    assert!(config.build_root.exists());
    assert!(data_path.exists());

    // Check permissions (should be 0o755 for user directories)
    use std::os::unix::fs::PermissionsExt;
    let perms = std::fs::metadata(&config.root_dir)
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(perms & 0o777, 0o755);
}

#[test]
fn test_repo_config_new() {
    let repo_type = RepoType::Deb {
        dist: "jammy".to_string(),
        component: "main".to_string(),
    };

    let repo = RepoConfig::new(
        "test-repo".to_string(),
        repo_type,
        "https://example.com/repo".to_string(),
    );

    assert_eq!(repo.name, "test-repo");
    assert!(matches!(repo.repo_type, RepoType::Deb { .. }));
    assert_eq!(repo.url, "https://example.com/repo");
    assert!(repo.enabled);
}

#[test]
fn test_repo_config_tarball() {
    let repo_type = RepoType::Tarball {
        archive_type: "tar.xz".to_string(),
        install_path: "/opt".to_string(),
    };

    let repo = RepoConfig::new(
        "test-tarball".to_string(),
        repo_type,
        "https://example.com/tarballs".to_string(),
    );

    assert_eq!(repo.name, "test-tarball");
    assert!(matches!(repo.repo_type, RepoType::Tarball { .. }));
}

#[test]
fn test_repo_config_rpm() {
    let repo_type = RepoType::Rpm;

    let repo = RepoConfig::new(
        "test-rpm".to_string(),
        repo_type,
        "https://example.com/rpm".to_string(),
    );

    assert_eq!(repo.name, "test-rpm");
    assert!(matches!(repo.repo_type, RepoType::Rpm));
}

#[test]
fn test_repo_config_https_url_valid() {
    let repo_type = RepoType::Rpm;

    // HTTPS URLs should be valid
    let repo = RepoConfig::new(
        "test-https".to_string(),
        repo_type,
        "https://example.com/repo".to_string(),
    );

    assert!(repo.is_ok());
    let repo = repo.unwrap();
    assert_eq!(repo.url, "https://example.com/repo");
}

#[test]
fn test_repo_config_http_url_invalid() {
    let repo_type = RepoType::Rpm;

    // HTTP URLs should be rejected
    let repo = RepoConfig::new(
        "test-http".to_string(),
        repo_type,
        "http://example.com/repo".to_string(),
    );

    assert!(repo.is_err());
    assert!(repo.unwrap_err().to_string().contains("HTTPS"));
}

#[test]
fn test_repo_config_file_url_invalid() {
    let repo_type = RepoType::Rpm;

    // file:// URLs should be rejected
    let repo = RepoConfig::new(
        "test-file".to_string(),
        repo_type,
        "file:///path/to/repo".to_string(),
    );

    assert!(repo.is_err());
    assert!(repo.unwrap_err().to_string().contains("HTTPS"));
}

#[test]
fn test_repo_config_ftp_url_invalid() {
    let repo_type = RepoType::Rpm;

    // ftp:// URLs should be rejected
    let repo = RepoConfig::new(
        "test-ftp".to_string(),
        repo_type,
        "ftp://example.com/repo".to_string(),
    );

    assert!(repo.is_err());
    assert!(repo.unwrap_err().to_string().contains("HTTPS"));
}

#[test]
fn test_repo_config_invalid_url_format() {
    let repo_type = RepoType::Rpm;

    // Invalid URL format should be rejected
    let repo = RepoConfig::new(
        "test-invalid".to_string(),
        repo_type,
        "not-a-url".to_string(),
    );

    assert!(repo.is_err());
}

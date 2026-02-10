use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use toml::Value;
use url::Url;

use crate::core::errors::{IiError, Result};
use crate::infra::loading_animations::LoadingAnimation;

/// Configuration mode: system-wide or user-local
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigMode {
    /// System-wide configuration (requires root/sudo)
    System,
    /// User-local configuration (no sudo required)
    User,
}

/// Main configuration structure for ii
#[derive(Debug, Clone)]
pub struct Config {
    pub root_dir: PathBuf,
    pub repos_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub keys_dir: PathBuf,
    pub db_path: PathBuf,
    pub log_path: PathBuf,
    pub build_root: PathBuf,
    pub journal_dir: PathBuf,
    pub loading_animation: LoadingAnimation,
    pub dry_run: bool,
    pub mode: ConfigMode,
    pub rate_limiter: std::sync::Arc<crate::infra::rate_limit::RateLimiter>,
    /// User to drop privileges to for worker tasks (defaults to "nobody")
    pub worker_user: String,
}

impl Config {
    /// Create a new Config instance with default user-local paths
    pub fn new() -> Result<Self> {
        Self::with_mode(ConfigMode::User)
    }

    /// Create a new Config instance with system-wide paths
    pub fn system() -> Result<Self> {
        Self::with_mode(ConfigMode::System)
    }

    /// Create a new Config instance with the specified mode
    pub fn with_mode(mode: ConfigMode) -> Result<Self> {
        let (root_dir, cache_dir, data_dir, log_dir) = match mode {
            ConfigMode::System => (
                PathBuf::from("/etc/ii"),
                PathBuf::from("/var/cache/ii"),
                PathBuf::from("/var/lib/ii"),
                PathBuf::from("/var/log/ii"),
            ),
            ConfigMode::User => (
                dirs::config_dir()
                    .unwrap_or_else(|| PathBuf::from("~/.config"))
                    .join("ii"),
                dirs::cache_dir()
                    .unwrap_or_else(|| PathBuf::from("~/.cache"))
                    .join("ii"),
                dirs::data_dir()
                    .unwrap_or_else(|| PathBuf::from("~/.local/share"))
                    .join("ii"),
                dirs::config_dir()
                    .unwrap_or_else(|| PathBuf::from("~/.config"))
                    .join("ii"),
            ),
        };

        Ok(Self {
            root_dir: root_dir.clone(),
            repos_dir: root_dir.join("repos"),
            cache_dir: cache_dir.clone(),
            keys_dir: root_dir.join("keys"),
            db_path: data_dir.join("ii.db"),
            log_path: log_dir.join("ii.log"),
            build_root: root_dir.join("build"),
            journal_dir: data_dir.join("journal"),
            loading_animation: LoadingAnimation::Bar,
            dry_run: false,
            mode,
            rate_limiter: std::sync::Arc::new(crate::infra::rate_limit::RateLimiter::new()),
            worker_user: "nobody".to_string(),
        })
    }

    /// Ensure all user directories exist with normal permissions (0o755)
    /// System directories should be created by the install script, not at runtime
    pub fn ensure_directories(&self) -> Result<()> {
        match self.mode {
            ConfigMode::User => self.ensure_user_directories(),
            ConfigMode::System => self.ensure_system_directories(),
        }
    }

    /// Ensure user directories exist with normal permissions (0o755)
    /// This creates directories without sudo, suitable for user-local operations
    fn ensure_user_directories(&self) -> Result<()> {
        let dirs = [
            &self.root_dir,
            &self.repos_dir,
            &self.cache_dir,
            &self.keys_dir,
            &self.build_root,
            &self.journal_dir,
        ];

        // Always call create_dir_all - it's idempotent and safe
        for dir in dirs {
            fs::create_dir_all(dir).map_err(|e| IiError::IoError(e))?;
            // Set permissions unconditionally (idempotent)
            let mut perms = fs::metadata(dir)
                .map_err(|e| IiError::IoError(e))?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(dir, perms).map_err(|e| IiError::IoError(e))?;
        }

        // Ensure parent directory for db_path exists with normal permissions
        if let Some(parent) = self.db_path.parent() {
            let existed = parent.exists();
            fs::create_dir_all(parent).map_err(|e| IiError::IoError(e))?;
            // Set normal permissions (0o755 - readable/executable by all, writable by owner)
            if !existed {
                let mut perms = fs::metadata(parent)
                    .map_err(|e| IiError::IoError(e))?
                    .permissions();
                perms.set_mode(0o755);
                fs::set_permissions(parent, perms).map_err(|e| IiError::IoError(e))?;
            }
        }

        Ok(())
    }

    /// Ensure system directories exist
    /// Note: System directories should be created by the install script with sudo.
    /// This method is a fallback that attempts to create them if they don't exist,
    /// but will fail if not running with appropriate permissions.
    fn ensure_system_directories(&self) -> Result<()> {
        let dirs = [
            &self.root_dir,
            &self.repos_dir,
            &self.cache_dir,
            &self.keys_dir,
            &self.build_root,
            &self.journal_dir,
        ];

        for dir in dirs {
            // Check if directory exists before creating
            let existed = dir.exists();
            fs::create_dir_all(dir).map_err(|e| IiError::IoError(e))?;
            // Only set normal permissions (0o755) on newly created directories
            if !existed {
                let mut perms = fs::metadata(dir)
                    .map_err(|e| IiError::IoError(e))?
                    .permissions();
                perms.set_mode(0o755);
                fs::set_permissions(dir, perms).map_err(|e| IiError::IoError(e))?;
            }
        }

        // Ensure parent directory for db_path exists
        if let Some(parent) = self.db_path.parent() {
            let existed = parent.exists();
            fs::create_dir_all(parent).map_err(|e| IiError::IoError(e))?;
            if !existed {
                let mut perms = fs::metadata(parent)
                    .map_err(|e| IiError::IoError(e))?
                    .permissions();
                perms.set_mode(0o755);
                fs::set_permissions(parent, perms).map_err(|e| IiError::IoError(e))?;
            }
        }

        Ok(())
    }

    /// Load a repository configuration by name
    pub fn load_repo(&self, name: &str) -> Result<RepoConfig> {
        let repo_file = self.repos_dir.join(format!("{}.toml", name));
        tracing::info!("load_repo: loading '{}' from {:?}", name, repo_file);
        
        if !repo_file.exists() {
            tracing::warn!("load_repo: file does not exist");
            return Err(IiError::RepoNotFound(name.to_string()));
        }

        let content =
            fs::read_to_string(&repo_file).map_err(|e| {
                tracing::error!("load_repo: failed to read file: {}", e);
                IiError::ConfigParseError(e.to_string())
            })?;

        tracing::info!("load_repo: file content length: {} bytes", content.len());
        if content.trim().is_empty() {
            tracing::error!("load_repo: file is empty");
            return Err(IiError::ConfigParseError("File is empty".to_string()));
        }

        let value: Value = content
            .parse::<Value>()
            .map_err(|e| {
                tracing::error!("load_repo: failed to parse TOML: {}", e);
                IiError::ConfigParseError(e.to_string())
            })?;
        
        tracing::info!("load_repo: successfully parsed TOML");
        RepoConfig::from_toml(name, &value)
    }

    /// List all configured repositories
    pub fn list_repos(&self) -> Result<Vec<RepoConfig>> {
        tracing::info!("list_repos: checking repos_dir at {:?}", self.repos_dir);
        
        if !self.repos_dir.exists() {
            tracing::warn!("list_repos: repos_dir does not exist");
            return Ok(vec![]);
        }

        let mut repos = Vec::new();

        for entry in fs::read_dir(&self.repos_dir).map_err(|e| IiError::IoError(e))? {
            let entry = entry.map_err(|e| IiError::IoError(e))?;
            let path = entry.path();

            tracing::info!("list_repos: found file {:?}", path);

            if path.extension().map(|ext| ext.to_str()) == Some(Some("toml")) {
                if let Some(name) = path.file_stem().and_then(|n| n.to_str()) {
                    tracing::info!("list_repos: attempting to load repo '{}'", name);
                    match self.load_repo(name) {
                        Ok(repo) => {
                            tracing::info!("list_repos: successfully loaded repo '{}'", name);
                            repos.push(repo);
                        }
                        Err(e) => {
                            tracing::error!("list_repos: failed to load repo '{}': {}", name, e);
                            continue;
                        }
                    }
                }
            }
        }

        tracing::info!("list_repos: returning {} repos", repos.len());
        Ok(repos)
    }

    /// Save a repository configuration
    pub fn save_repo(&self, repo: &RepoConfig) -> Result<()> {
        let repo_file = self.repos_dir.join(format!("{}.toml", repo.name));

        let value = repo.to_toml();
        let content =
            toml::to_string(&value).map_err(|e| IiError::ConfigSaveError(e.to_string()))?;

        fs::write(&repo_file, content).map_err(|e| IiError::IoError(e))
    }

    /// Remove a repository configuration
    pub fn remove_repo(&self, name: &str) -> Result<()> {
        let repo_file = self.repos_dir.join(format!("{}.toml", name));

        if !repo_file.exists() {
            return Err(IiError::RepoNotFound(name.to_string()));
        }

        fs::remove_file(&repo_file).map_err(|e| IiError::IoError(e))
    }

    /// Check if a repository configuration already exists
    pub fn repo_exists(&self, name: &str) -> bool {
        let repo_file = self.repos_dir.join(format!("{}.toml", name));
        tracing::info!("repo_exists: checking for '{}' at {:?}", name, repo_file);
        let exists = repo_file.exists();
        tracing::info!("repo_exists: '{}' exists: {}", name, exists);
        exists
    }

    /// Set the loading animation type
    pub fn set_loading_animation(&mut self, animation: LoadingAnimation) {
        self.loading_animation = animation;
    }

    /// Get the current loading animation type
    pub fn loading_animation(&self) -> LoadingAnimation {
        self.loading_animation
    }

    /// Set dry run mode
    pub fn set_dry_run(&mut self, dry_run: bool) {
        self.dry_run = dry_run;
    }

    /// Get dry run mode
    pub fn dry_run(&self) -> bool {
        self.dry_run
    }

    /// Get Flatpak installation path based on mode
    pub fn flatpak_install_path(&self, system: bool) -> &'static str {
        if system || (self.mode == ConfigMode::System) {
            "/var/lib/flatpak"
        } else {
            "~/.local/share/flatpak"
        }
    }

    /// Get AppImage installation path based on mode
    pub fn appimage_install_path(&self, system: bool) -> &'static str {
        if system || (self.mode == ConfigMode::System) {
            "/usr/local/bin"
        } else {
            "~/.local/applications"
        }
    }

    /// Get tarball installation path based on mode
    pub fn tarball_install_path(&self, system: bool) -> &'static str {
        if system || (self.mode == ConfigMode::System) {
            "/usr/local/bin"
        } else {
            "~/.local/bin"
        }
    }

    /// Get native package installation path (always system-wide)
    pub fn native_install_path(&self) -> &'static str {
        "/usr/bin"
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::new().unwrap_or_else(|_| Self {
            root_dir: PathBuf::from("~/.config/ii"),
            repos_dir: PathBuf::from("~/.config/ii/repos"),
            cache_dir: PathBuf::from("~/.cache/ii"),
            keys_dir: PathBuf::from("~/.config/ii/keys"),
            db_path: PathBuf::from("~/.local/share/ii/ii.db"),
            log_path: PathBuf::from("~/.config/ii/ii.log"),
            build_root: PathBuf::from("~/.config/ii/build"),
            journal_dir: PathBuf::from("~/.local/share/ii/journal"),
            loading_animation: LoadingAnimation::Bar,
            dry_run: false,
            mode: ConfigMode::User,
            rate_limiter: std::sync::Arc::new(crate::infra::rate_limit::RateLimiter::new()),
            worker_user: "nobody".to_string(),
        })
    }
}

/// Repository type enumeration
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RepoType {
    Deb {
        dist: String,
        component: String,
        #[serde(default)]
        key_url: Option<String>,
    },
    Rpm {
        #[serde(default)]
        key_url: Option<String>,
    },
    Tarball {
        archive_type: String,
        install_path: String,
    },
}

/// Repository configuration structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoConfig {
    pub name: String,
    pub repo_type: RepoType,
    pub url: String,
    #[serde(default)]
    pub enabled: bool,
}

impl RepoConfig {
    /// Validate repository name for security
    fn validate_name(name: &str) -> Result<()> {
        if name.is_empty() {
            return Err(IiError::ConfigParseError(
                "Repository name cannot be empty".to_string(),
            ));
        }

        // Only allow alphanumeric, hyphens, underscores, and periods
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == '.')
        {
            return Err(IiError::ConfigParseError(
                format!("Repository name '{}' contains invalid characters (only alphanumeric, '-', '_', '.' allowed)", name)
            ));
        }

        // Check for path traversal sequences
        if name.contains("..") || name.starts_with('/') {
            return Err(IiError::ConfigParseError(format!(
                "Repository name '{}' contains path traversal pattern",
                name
            )));
        }

        Ok(())
    }

    /// Validate repository URL for security - only HTTPS is allowed
    fn validate_url(url: &str) -> Result<()> {
        // Parse the URL to validate its structure
        let parsed_url = Url::parse(url)
            .map_err(|e| IiError::InvalidRepoUrl(format!("Invalid URL format: {}", e)))?;

        // Only allow HTTPS scheme for security
        // Reject file://, ftp://, http://, and any other schemes
        if parsed_url.scheme() != "https" {
            return Err(IiError::InvalidRepoUrl(
                "Repository URL must use HTTPS scheme".to_string(),
            ));
        }

        Ok(())
    }

    /// Create a new repository configuration
    pub fn new(name: String, repo_type: RepoType, url: String) -> Result<Self> {
        // Validate repository name
        Self::validate_name(&name)?;

        // Validate repository URL - only HTTPS allowed
        Self::validate_url(&url)?;

        Ok(Self {
            name,
            repo_type,
            url,
            enabled: true,
        })
    }

    /// Convert to TOML value
    pub fn to_toml(&self) -> Value {
        let mut map = toml::map::Map::new();
        map.insert("name".to_string(), Value::String(self.name.clone()));

        match &self.repo_type {
            RepoType::Deb { dist, component, key_url } => {
                let mut deb_map = toml::map::Map::new();
                deb_map.insert("type".to_string(), Value::String("deb".to_string()));
                deb_map.insert("dist".to_string(), Value::String(dist.clone()));
                deb_map.insert("component".to_string(), Value::String(component.clone()));
                if let Some(key) = key_url {
                    deb_map.insert("key_url".to_string(), Value::String(key.clone()));
                }
                map.insert("deb".to_string(), Value::Table(deb_map));
            }
            RepoType::Rpm { key_url } => {
                let mut rpm_map = toml::map::Map::new();
                rpm_map.insert("type".to_string(), Value::String("rpm".to_string()));
                if let Some(key) = key_url {
                    rpm_map.insert("key_url".to_string(), Value::String(key.clone()));
                }
                map.insert("rpm".to_string(), Value::Table(rpm_map));
            }
            RepoType::Tarball {
                archive_type,
                install_path,
            } => {
                let mut tb_map = toml::map::Map::new();
                tb_map.insert("type".to_string(), Value::String("tarball".to_string()));
                tb_map.insert(
                    "archive_type".to_string(),
                    Value::String(archive_type.clone()),
                );
                tb_map.insert(
                    "install_path".to_string(),
                    Value::String(install_path.clone()),
                );
                map.insert("tarball".to_string(), Value::Table(tb_map));
            }
        }

        map.insert("url".to_string(), Value::String(self.url.clone()));
        map.insert("enabled".to_string(), Value::Boolean(self.enabled));

        Value::Table(map)
    }

    /// Parse from TOML value
    pub fn from_toml(name: &str, value: &Value) -> Result<Self> {
        // Validate repository name when loading from config
        Self::validate_name(name)?;

        let table = value.as_table().ok_or_else(|| {
            IiError::ConfigParseError("Invalid repository configuration".to_string())
        })?;

        let url = table
            .get("url")
            .and_then(|v| v.as_str())
            .ok_or_else(|| IiError::ConfigParseError("Missing URL".to_string()))?
            .to_string();

        // Validate repository URL - only HTTPS allowed
        Self::validate_url(&url)?;

        let enabled = table
            .get("enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let repo_type = if let Some(deb) = table.get("deb") {
            let deb_table = deb.as_table().ok_or_else(|| {
                IiError::ConfigParseError("Invalid deb configuration".to_string())
            })?;

            let dist = deb_table
                .get("dist")
                .and_then(|v| v.as_str())
                .ok_or_else(|| IiError::ConfigParseError("Missing dist".to_string()))?
                .to_string();

            let component = deb_table
                .get("component")
                .and_then(|v| v.as_str())
                .unwrap_or("main")
                .to_string();

            let key_url = deb_table
                .get("key_url")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            RepoType::Deb { dist, component, key_url }
        } else if let Some(rpm) = table.get("rpm") {
            let rpm_table = rpm.as_table().ok_or_else(|| {
                IiError::ConfigParseError("Invalid rpm configuration".to_string())
            })?;

            let key_url = rpm_table
                .get("key_url")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            RepoType::Rpm { key_url }
        } else if let Some(tb) = table.get("tarball") {
            let tb_table = tb.as_table().ok_or_else(|| {
                IiError::ConfigParseError("Invalid tarball configuration".to_string())
            })?;

            let archive_type = tb_table
                .get("archive_type")
                .and_then(|v| v.as_str())
                .unwrap_or("tar.gz")
                .to_string();

            let install_path = tb_table
                .get("install_path")
                .and_then(|v| v.as_str())
                .unwrap_or("/usr/local")
                .to_string();

            RepoType::Tarball {
                archive_type,
                install_path,
            }
        } else {
            return Err(IiError::ConfigParseError(
                "Unknown repository type".to_string(),
            ));
        };

        Ok(Self {
            name: name.to_string(),
            repo_type,
            url,
            enabled,
        })
    }
}

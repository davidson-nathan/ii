//! Configuration path derivation and directory layout.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use crate::cli::output::OutputStyle;
use crate::cli::theme::ThemeName;
use crate::core::cache::CacheConfig as RuntimeCacheConfig;
use crate::core::errors::{IiError, Result};
use crate::infra::loading_animations::LoadingAnimation;
use crate::infra::progress::SpinnerTheme;

use super::policy::PackagePolicy;
use super::types::{Config, ConfigMode, RepoConfig};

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
        let (root_dir, default_cache_dir, data_dir, system_config_dir) = match mode {
            ConfigMode::System => (
                PathBuf::from("/etc/ii"),
                PathBuf::from("/var/cache/ii"),
                PathBuf::from("/var/lib/ii"),
                PathBuf::from("/etc/ii"), // System configs are in /etc/ii/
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
                PathBuf::from("/etc/ii"), // System configs only available in system mode
            ),
        };

        // For system mode, log_path is in /etc/ii/; for user mode, in log_dir
        let log_path = match mode {
            ConfigMode::System => root_dir.join("ii.log"),
            ConfigMode::User => dirs::config_dir()
                .unwrap_or_else(|| PathBuf::from("~/.config"))
                .join("ii/ii.log"),
        };

        let config = Self {
            root_dir: root_dir.clone(),
            repos_dir: root_dir.join("repos.d"),
            apps_dir: root_dir.join("apps.d"),
            system_dir: system_config_dir.join("system.d"),
            user_dir: root_dir.join("user.d"),
            cache_dir: default_cache_dir.clone(),
            cache: RuntimeCacheConfig {
                directory: Some(default_cache_dir),
                ..RuntimeCacheConfig::default()
            },
            keyrings_dir: root_dir.join("keyrings"),
            db_path: std::env::var_os("II_DATABASE_PATH")
                .map(PathBuf::from)
                .unwrap_or_else(|| data_dir.join("ii.db")),
            log_path,
            build_root: root_dir.join("build"),
            journal_dir: data_dir.join("journal"),
            loading_animation: LoadingAnimation::MovingDots,
            spinner_theme: SpinnerTheme::Ocean,
            theme: ThemeName::Default,
            output_style: OutputStyle::Polished,
            spinner_min_message_interval_ms: 500,
            dry_run: false,
            mode,
            rate_limiter: std::sync::Arc::new(crate::infra::rate_limit::RateLimiter::new()),
            worker_user: "nobody".to_string(),
            max_cache_versions: 3,
            git_format_preference: None,
            policy: PackagePolicy::default(),
            verification: Default::default(),
        };

        Ok(config)
    }
    pub(crate) fn default_cache_dir_for_mode(mode: ConfigMode) -> PathBuf {
        match mode {
            ConfigMode::System => PathBuf::from("/var/cache/ii"),
            ConfigMode::User => dirs::cache_dir()
                .unwrap_or_else(|| PathBuf::from("~/.cache"))
                .join("ii"),
        }
    }
    pub(crate) fn sync_cache_dir(&mut self) {
        self.cache_dir = self
            .cache
            .directory
            .clone()
            .unwrap_or_else(|| Self::default_cache_dir_for_mode(self.mode));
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
        use std::os::unix::fs::MetadataExt;

        // Only create user-local directories, skip system directories like /etc/ii/
        let dirs = [
            &self.root_dir,
            &self.repos_dir,
            &self.apps_dir,
            &self.user_dir,
            &self.cache_dir,
            &self.keyrings_dir,
            &self.build_root,
            &self.journal_dir,
        ];

        // Get current user's UID
        let current_uid = crate::infra::unix::real_uid();

        // Only create directories and set permissions on ones we own
        for dir in dirs {
            // Skip if directory is a system path (like /etc/ii/)
            if dir.to_string_lossy().starts_with("/etc/") {
                tracing::debug!("Skipping system directory in user mode: {}", dir.display());
                continue;
            }

            fs::create_dir_all(dir).map_err(IiError::IoError)?;

            // Only set permissions on directories we own
            // Skip if directory is owned by another user (e.g., root)
            if let Ok(metadata) = fs::metadata(dir) {
                let dir_uid = metadata.uid();
                if dir_uid == current_uid {
                    let mut perms = metadata.permissions();
                    perms.set_mode(0o755);
                    if let Err(e) = fs::set_permissions(dir, perms) {
                        tracing::warn!("Failed to set permissions on {}: {}", dir.display(), e);
                        // Continue anyway - permissions issue is non-fatal
                    }
                } else {
                    tracing::debug!(
                        "Skipping permission change on {} (owned by uid {}, current uid: {})",
                        dir.display(),
                        dir_uid,
                        current_uid
                    );
                }
            }
        }

        // Ensure parent directory for db_path exists with normal permissions
        if let Some(parent) = self.db_path.parent() {
            // Skip if db_path is in a system location
            if parent.to_string_lossy().starts_with("/etc/") {
                tracing::debug!(
                    "Skipping system db_path parent in user mode: {}",
                    parent.display()
                );
            } else {
                let existed = parent.exists();
                fs::create_dir_all(parent).map_err(IiError::IoError)?;
                // Only set normal permissions (0o755) on directories we own
                if !existed {
                    if let Ok(metadata) = fs::metadata(parent) {
                        let parent_uid = metadata.uid();
                        if parent_uid == current_uid {
                            let mut perms = metadata.permissions();
                            perms.set_mode(0o755);
                            if let Err(e) = fs::set_permissions(parent, perms) {
                                tracing::warn!(
                                    "Failed to set permissions on {}: {}",
                                    parent.display(),
                                    e
                                );
                            }
                        }
                    }
                }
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
            &self.apps_dir,
            &self.system_dir,
            &self.user_dir,
            &self.cache_dir,
            &self.keyrings_dir,
            &self.build_root,
            &self.journal_dir,
        ];

        for dir in dirs {
            // Check if directory exists before creating
            let existed = dir.exists();
            fs::create_dir_all(dir).map_err(IiError::IoError)?;
            // Only set normal permissions (0o755) on newly created directories
            if !existed {
                let mut perms = fs::metadata(dir).map_err(IiError::IoError)?.permissions();
                perms.set_mode(0o755);
                fs::set_permissions(dir, perms).map_err(IiError::IoError)?;
            }
        }

        // Ensure parent directory for db_path exists
        if let Some(parent) = self.db_path.parent() {
            let existed = parent.exists();
            fs::create_dir_all(parent).map_err(IiError::IoError)?;
            if !existed {
                let mut perms = fs::metadata(parent)
                    .map_err(IiError::IoError)?
                    .permissions();
                perms.set_mode(0o755);
                fs::set_permissions(parent, perms).map_err(IiError::IoError)?;
            }
        }

        Ok(())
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
            "/opt/ii/appimage"
        } else {
            "~/.local/share/ii/appimage"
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
    /// List all repositories from config files
    pub fn list_repos(&self) -> Result<Vec<RepoConfig>> {
        let mut repos = Vec::new();

        if !self.repos_dir.exists() {
            return Ok(repos);
        }

        for entry in std::fs::read_dir(&self.repos_dir).map_err(IiError::IoError)? {
            let entry = entry.map_err(IiError::IoError)?;
            let path = entry.path();

            if path.extension().and_then(|s| s.to_str()) == Some("conf") {
                if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                    match self.load_repo(name) {
                        Ok(repo) => repos.push(repo),
                        Err(e) => {
                            tracing::warn!("Failed to load repo config from {:?}: {}", path, e);
                        }
                    }
                }
            }
        }

        Ok(repos)
    }
    /// Load a repository config by name
    pub fn load_repo(&self, name: &str) -> Result<RepoConfig> {
        let path = self.repos_dir.join(format!("{}.conf", name));

        if !path.exists() {
            return Err(IiError::ConfigParseError(format!(
                "Repository '{}' not found",
                name
            )));
        }

        let content = std::fs::read_to_string(&path).map_err(IiError::IoError)?;
        let value: toml::Value = toml::from_str(&content).map_err(|e| {
            IiError::ConfigParseError(format!("Invalid TOML in {}: {}", path.display(), e))
        })?;

        RepoConfig::from_toml(name, &value)
    }
    /// Save a repository config
    pub fn save_repo(&self, repo: &RepoConfig) -> Result<()> {
        std::fs::create_dir_all(&self.repos_dir).map_err(IiError::IoError)?;

        let path = self.repos_dir.join(format!("{}.conf", repo.name));
        // Use custom TOML formatting to produce table headers like [rpm] instead of inline tables
        let content = repo.to_toml_string();

        std::fs::write(&path, content).map_err(IiError::IoError)?;
        tracing::info!("Saved repository config to {:?}", path);

        Ok(())
    }
    /// Remove a repository config
    pub fn remove_repo(&self, name: &str) -> Result<()> {
        let path = self.repos_dir.join(format!("{}.conf", name));

        if !path.exists() {
            return Err(IiError::ConfigParseError(format!(
                "Repository '{}' not found",
                name
            )));
        }

        std::fs::remove_file(&path).map_err(IiError::IoError)?;
        tracing::info!("Removed repository config at {:?}", path);

        Ok(())
    }
    /// Check if a repository exists
    pub fn repo_exists(&self, name: &str) -> bool {
        let path = self.repos_dir.join(format!("{}.conf", name));
        path.exists()
    }
}

use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use toml::Value;
use url::Url;

use crate::cli::theme::ThemeName;
use crate::core::cache::{parse_duration, parse_size, CacheConfig as RuntimeCacheConfig};
use crate::core::errors::{IiError, Result};
use crate::core::IoResultExt;
use crate::infra::loading_animations::LoadingAnimation;
use crate::infra::progress::{SpinnerOptions, SpinnerTheme};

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
    /// Directory for repository configurations (repos.d)
    pub repos_dir: PathBuf,
    /// Directory for app configurations (apps.d)
    pub apps_dir: PathBuf,
    /// Directory for system package configurations (system.d)
    pub system_dir: PathBuf,
    /// Directory for user package configurations (user.d)
    pub user_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub cache: RuntimeCacheConfig,
    pub keyrings_dir: PathBuf,
    pub db_path: PathBuf,
    pub log_path: PathBuf,
    pub build_root: PathBuf,
    pub journal_dir: PathBuf,
    pub loading_animation: LoadingAnimation,
    pub spinner_theme: SpinnerTheme,
    pub theme: ThemeName,
    pub spinner_min_message_interval_ms: u64,
    pub dry_run: bool,
    pub mode: ConfigMode,
    pub rate_limiter: std::sync::Arc<crate::infra::rate_limit::RateLimiter>,
    /// User to drop privileges to for worker tasks (defaults to "nobody")
    pub worker_user: String,
    /// Maximum number of cached versions to keep for each package (default: 3)
    pub max_cache_versions: usize,
    /// Preferred git release asset format (e.g. "tar.gz", "deb", "rpm")
    pub git_format_preference: Option<String>,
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
            db_path: data_dir.join("ii.db"),
            log_path,
            build_root: root_dir.join("build"),
            journal_dir: data_dir.join("journal"),
            loading_animation: LoadingAnimation::MovingDots,
            spinner_theme: SpinnerTheme::Ocean,
            theme: ThemeName::Default,
            spinner_min_message_interval_ms: 500,
            dry_run: false,
            mode,
            rate_limiter: std::sync::Arc::new(crate::infra::rate_limit::RateLimiter::new()),
            worker_user: "nobody".to_string(),
            max_cache_versions: 3,
            git_format_preference: None,
        };

        Ok(config)
    }

    fn default_cache_dir_for_mode(mode: ConfigMode) -> PathBuf {
        match mode {
            ConfigMode::System => PathBuf::from("/var/cache/ii"),
            ConfigMode::User => dirs::cache_dir()
                .unwrap_or_else(|| PathBuf::from("~/.cache"))
                .join("ii"),
        }
    }

    fn sync_cache_dir(&mut self) {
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
        let current_uid = unsafe { libc::getuid() };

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

    /// Set the loading animation type
    pub fn set_loading_animation(&mut self, animation: LoadingAnimation) {
        self.loading_animation = animation;
    }

    /// Get the current loading animation type
    pub fn loading_animation(&self) -> LoadingAnimation {
        self.loading_animation
    }

    /// Set the spinner theme.
    pub fn set_spinner_theme(&mut self, theme: SpinnerTheme) {
        self.spinner_theme = theme;
    }

    /// Get the spinner theme.
    pub fn spinner_theme(&self) -> SpinnerTheme {
        self.spinner_theme
    }

    /// Set CLI output theme.
    pub fn set_theme(&mut self, theme: ThemeName) {
        self.theme = theme;
    }

    /// Get CLI output theme.
    pub fn theme(&self) -> ThemeName {
        self.theme
    }

    /// Set minimum interval between spinner message updates in milliseconds.
    pub fn set_spinner_min_message_interval_ms(&mut self, ms: u64) {
        // Keep this within practical bounds to avoid freezing updates or terminal spam.
        self.spinner_min_message_interval_ms = ms.clamp(50, 10_000);
    }

    /// Get minimum spinner message update interval in milliseconds.
    pub fn spinner_min_message_interval_ms(&self) -> u64 {
        self.spinner_min_message_interval_ms
    }

    /// Build centralized spinner options from current config values.
    pub fn spinner_options(&self) -> SpinnerOptions {
        let mut options = SpinnerOptions::for_loading_animation(self.loading_animation());
        options.theme = self.spinner_theme();
        options.min_message_interval =
            std::time::Duration::from_millis(self.spinner_min_message_interval_ms());
        options
    }

    /// Load runtime config and apply supported settings.
    ///
    /// Load precedence for theme:
    /// - environment (`II_THEME`) lowest
    /// - config file (`ii.conf` or `config.toml`)
    /// - CLI override is applied later in `main.rs`
    pub fn load_main_config(&mut self) -> Result<()> {
        self.apply_theme_env_override();
        self.load_main_config_file(&self.root_dir.join("ii.conf"), "ii.conf")?;
        self.load_main_config_file(&self.root_dir.join("config.toml"), "config.toml")?;
        self.apply_cache_env_overrides()?;
        self.sync_cache_dir();
        Ok(())
    }

    fn load_main_config_file(&mut self, path: &std::path::Path, label: &str) -> Result<()> {
        if !path.exists() {
            return Ok(());
        }

        let content = fs::read_to_string(path).to_io_result()?;
        let value: Value = toml::from_str(&content)
            .map_err(|e| IiError::ConfigParseError(format!("Invalid {}: {}", label, e)))?;
        let table = value
            .as_table()
            .ok_or_else(|| IiError::ConfigParseError(format!("Invalid {} root table", label)))?;
        self.apply_main_config_table(table)
    }

    fn apply_main_config_table(&mut self, table: &toml::value::Table) -> Result<()> {
        if let Some(theme_name) = table.get("theme").and_then(|v| v.as_str()) {
            if let Ok(parsed_theme) = theme_name.parse::<ThemeName>() {
                self.set_theme(parsed_theme);
            }
        }

        if let Some(theme_table) = table.get("theme").and_then(|v| v.as_table()) {
            if let Some(theme_name) = theme_table.get("name").and_then(|v| v.as_str()) {
                if let Ok(parsed_theme) = theme_name.parse::<ThemeName>() {
                    self.set_theme(parsed_theme);
                }
            }
        }

        if let Some(animation) = table.get("loading_animation").and_then(|v| v.as_str()) {
            if let Ok(parsed) = animation.parse::<LoadingAnimation>() {
                self.set_loading_animation(parsed);
            }
        }

        if let Some(dry_run) = table.get("dry_run").and_then(|v| v.as_bool()) {
            self.set_dry_run(dry_run);
        }

        if let Some(worker_user) = table.get("worker_user").and_then(|v| v.as_str()) {
            self.worker_user = worker_user.to_string();
        }

        if let Some(spinner) = table.get("spinner").and_then(|v| v.as_table()) {
            if let Some(theme) = spinner.get("theme").and_then(|v| v.as_str()) {
                if let Ok(parsed_theme) = theme.parse::<SpinnerTheme>() {
                    self.set_spinner_theme(parsed_theme);
                }
            }
            if let Some(ms) = spinner
                .get("min_message_interval_ms")
                .and_then(|v| v.as_integer())
            {
                if ms >= 0 {
                    self.set_spinner_min_message_interval_ms(ms as u64);
                }
            }
        }

        if let Some(git) = table.get("git").and_then(|v| v.as_table()) {
            if let Some(format_preference) = git.get("format_preference").and_then(|v| v.as_str()) {
                let value = format_preference.trim();
                if !value.is_empty() {
                    self.git_format_preference = Some(value.to_string());
                }
            }
        }

        if let Some(cache) = table.get("cache").and_then(|v| v.as_table()) {
            if let Some(directory) = cache.get("directory").and_then(|v| v.as_str()) {
                let value = directory.trim();
                self.cache.directory = if value.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(value))
                };
            }

            if let Some(download_ttl) = cache.get("download_ttl").and_then(|v| v.as_str()) {
                self.cache.download_ttl = parse_duration(download_ttl)?;
            }

            if let Some(git_ttl) = cache.get("git_metadata_ttl").and_then(|v| v.as_str()) {
                self.cache.git_metadata_ttl = parse_duration(git_ttl)?;
            }

            if let Some(repo_ttl) = cache.get("repo_metadata_ttl").and_then(|v| v.as_str()) {
                self.cache.repo_metadata_ttl = parse_duration(repo_ttl)?;
            }

            if let Some(auto_cleanup) = cache.get("auto_cleanup").and_then(|v| v.as_bool()) {
                self.cache.auto_cleanup = auto_cleanup;
            }

            if let Some(value) = cache.get("auto_cleanup_threshold").and_then(|v| v.as_str()) {
                self.cache.auto_cleanup_threshold = parse_size(value)?;
            }

            if let Some(value) = cache.get("max_cache_size").and_then(|v| v.as_str()) {
                self.cache.max_cache_size = parse_size(value)?;
            }
        }

        Ok(())
    }

    /// Persist runtime settings to `ii.conf`.
    pub fn save_main_config(&self) -> Result<()> {
        let config_file = self.root_dir.join("ii.conf");

        let mut spinner = toml::map::Map::new();
        spinner.insert(
            "theme".to_string(),
            Value::String(self.spinner_theme().as_str().to_string()),
        );
        spinner.insert(
            "min_message_interval_ms".to_string(),
            Value::Integer(self.spinner_min_message_interval_ms() as i64),
        );

        let mut table = toml::map::Map::new();
        table.insert(
            "loading_animation".to_string(),
            Value::String(self.loading_animation().as_str().to_string()),
        );
        table.insert("dry_run".to_string(), Value::Boolean(self.dry_run()));
        table.insert(
            "worker_user".to_string(),
            Value::String(self.worker_user.clone()),
        );
        let mut theme = toml::map::Map::new();
        theme.insert("name".to_string(), Value::String(self.theme().to_string()));
        table.insert("theme".to_string(), Value::Table(theme));
        table.insert("spinner".to_string(), Value::Table(spinner));
        if let Some(format_preference) = &self.git_format_preference {
            let mut git = toml::map::Map::new();
            git.insert(
                "format_preference".to_string(),
                Value::String(format_preference.clone()),
            );
            table.insert("git".to_string(), Value::Table(git));
        }

        let mut cache = toml::map::Map::new();
        cache.insert(
            "directory".to_string(),
            Value::String(
                self.cache
                    .directory
                    .as_ref()
                    .and_then(|v| v.to_str())
                    .unwrap_or("")
                    .to_string(),
            ),
        );
        cache.insert(
            "download_ttl".to_string(),
            Value::String(format_duration(self.cache.download_ttl)),
        );
        cache.insert(
            "git_metadata_ttl".to_string(),
            Value::String(format_duration(self.cache.git_metadata_ttl)),
        );
        cache.insert(
            "repo_metadata_ttl".to_string(),
            Value::String(format_duration(self.cache.repo_metadata_ttl)),
        );
        cache.insert(
            "auto_cleanup".to_string(),
            Value::Boolean(self.cache.auto_cleanup),
        );
        cache.insert(
            "auto_cleanup_threshold".to_string(),
            Value::String(format_size(self.cache.auto_cleanup_threshold)),
        );
        cache.insert(
            "max_cache_size".to_string(),
            Value::String(format_size(self.cache.max_cache_size)),
        );
        table.insert("cache".to_string(), Value::Table(cache));

        let content = toml::to_string_pretty(&Value::Table(table))
            .map_err(|e| IiError::ConfigSaveError(e.to_string()))?;

        fs::write(config_file, content).map_err(IiError::IoError)
    }

    pub fn apply_cache_cli_overrides(
        &mut self,
        directory: Option<PathBuf>,
        auto_cleanup: Option<bool>,
        auto_cleanup_threshold: Option<&str>,
    ) -> Result<()> {
        if let Some(path) = directory {
            self.cache.directory = Some(path);
        }
        if let Some(value) = auto_cleanup {
            self.cache.auto_cleanup = value;
        }
        if let Some(value) = auto_cleanup_threshold {
            self.cache.auto_cleanup_threshold = parse_size(value)?;
        }

        self.sync_cache_dir();
        Ok(())
    }

    pub fn cache_runtime_config(&self) -> RuntimeCacheConfig {
        let mut config = self.cache.clone();
        config.directory = Some(self.cache_dir.clone());
        config
    }

    pub fn apply_theme_env_override(&mut self) {
        if let Ok(value) = std::env::var("II_THEME") {
            let trimmed = value.trim();
            if let Ok(theme) = trimmed.parse::<ThemeName>() {
                self.set_theme(theme);
            }
        }
    }

    pub fn apply_cache_env_overrides(&mut self) -> Result<()> {
        if let Ok(value) = std::env::var("II_CACHE_DIR") {
            let trimmed = value.trim();
            self.cache.directory = if trimmed.is_empty() {
                None
            } else {
                Some(PathBuf::from(trimmed))
            };
        }

        if let Ok(value) = std::env::var("II_CACHE_DOWNLOAD_TTL") {
            self.cache.download_ttl = parse_duration(&value)?;
        }

        if let Ok(value) = std::env::var("II_CACHE_GIT_METADATA_TTL") {
            self.cache.git_metadata_ttl = parse_duration(&value)?;
        }

        if let Ok(value) = std::env::var("II_CACHE_REPO_METADATA_TTL") {
            self.cache.repo_metadata_ttl = parse_duration(&value)?;
        }

        if let Ok(value) = std::env::var("II_CACHE_AUTO_CLEANUP") {
            self.cache.auto_cleanup = parse_env_bool("II_CACHE_AUTO_CLEANUP", &value)?;
        }

        if let Ok(value) = std::env::var("II_CACHE_AUTO_CLEANUP_THRESHOLD") {
            self.cache.auto_cleanup_threshold = parse_size(&value)?;
        }

        if let Ok(value) = std::env::var("II_CACHE_MAX_CACHE_SIZE") {
            self.cache.max_cache_size = parse_size(&value)?;
        }

        self.sync_cache_dir();
        Ok(())
    }

    /// Set dry run mode
    pub fn set_dry_run(&mut self, dry_run: bool) {
        self.dry_run = dry_run;
    }

    /// Get dry run mode
    pub fn dry_run(&self) -> bool {
        self.dry_run
    }

    /// Preferred git release format from config, if set.
    pub fn git_format_preference(&self) -> Option<&str> {
        self.git_format_preference.as_deref()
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

fn parse_env_bool(name: &str, value: &str) -> Result<bool> {
    match value.trim().to_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(IiError::ConfigParseError(format!(
            "Invalid boolean value for {}: '{}'",
            name, value
        ))),
    }
}

fn format_duration(duration: std::time::Duration) -> String {
    let secs = duration.as_secs();
    if secs % (24 * 60 * 60) == 0 {
        return format!("{}d", secs / (24 * 60 * 60));
    }
    if secs % (60 * 60) == 0 {
        return format!("{}h", secs / (60 * 60));
    }
    if secs % 60 == 0 {
        return format!("{}m", secs / 60);
    }
    format!("{}s", secs)
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1024_u64.pow(4) {
        return format!("{}TB", bytes / 1024_u64.pow(4));
    }
    if bytes >= 1024_u64.pow(3) {
        return format!("{}GB", bytes / 1024_u64.pow(3));
    }
    if bytes >= 1024_u64.pow(2) {
        return format!("{}MB", bytes / 1024_u64.pow(2));
    }
    if bytes >= 1024 {
        return format!("{}KB", bytes / 1024);
    }
    format!("{}B", bytes)
}

impl Default for Config {
    fn default() -> Self {
        Self::new().unwrap_or_else(|_| Self {
            root_dir: PathBuf::from("~/.config/ii"),
            repos_dir: PathBuf::from("~/.config/ii/repos.d"),
            apps_dir: PathBuf::from("~/.config/ii/apps.d"),
            system_dir: PathBuf::from("/etc/ii/system.d"), // System configs only in system mode
            user_dir: PathBuf::from("~/.config/ii/user.d"),
            cache_dir: PathBuf::from("~/.cache/ii"),
            cache: RuntimeCacheConfig {
                directory: Some(PathBuf::from("~/.cache/ii")),
                ..RuntimeCacheConfig::default()
            },
            keyrings_dir: PathBuf::from("~/.config/ii/keyrings"),
            db_path: PathBuf::from("~/.local/share/ii/ii.db"),
            log_path: PathBuf::from("~/.config/ii/ii.log"),
            build_root: PathBuf::from("~/.config/ii/build"),
            journal_dir: PathBuf::from("~/.local/share/ii/journal"),
            loading_animation: LoadingAnimation::MovingDots,
            spinner_theme: SpinnerTheme::Ocean,
            theme: ThemeName::Default,
            spinner_min_message_interval_ms: 500,
            dry_run: false,
            mode: ConfigMode::User,
            rate_limiter: std::sync::Arc::new(crate::infra::rate_limit::RateLimiter::new()),
            worker_user: "nobody".to_string(),
            max_cache_versions: 3,
            git_format_preference: None,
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
    /// Arch Linux .zst package format
    Zst {
        /// Target architecture (e.g., "x86_64", "aarch64")
        arch: String,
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

        // Add name first (as top-level field)
        map.insert("name".to_string(), Value::String(self.name.to_string()));

        match &self.repo_type {
            RepoType::Deb {
                dist,
                component,
                key_url,
            } => {
                // Create [deb] section
                let mut deb_map = toml::map::Map::new();
                deb_map.insert("type".to_string(), Value::String("deb".to_string()));
                deb_map.insert("dist".to_string(), Value::String(dist.to_string()));
                deb_map.insert(
                    "component".to_string(),
                    Value::String(component.to_string()),
                );
                if let Some(key) = key_url {
                    deb_map.insert("key_url".to_string(), Value::String(key.to_string()));
                }
                // Insert as table so it gets [deb] header
                map.insert("deb".to_string(), Value::Table(deb_map));
            }
            RepoType::Rpm { key_url } => {
                // Create [rpm] section
                let mut rpm_map = toml::map::Map::new();
                rpm_map.insert("type".to_string(), Value::String("rpm".to_string()));
                if let Some(key) = key_url {
                    rpm_map.insert("key_url".to_string(), Value::String(key.to_string()));
                }
                // Insert as table so it gets [rpm] header
                map.insert("rpm".to_string(), Value::Table(rpm_map));
            }
            RepoType::Tarball {
                archive_type,
                install_path,
            } => {
                // Create [tarball] section
                let mut tb_map = toml::map::Map::new();
                tb_map.insert("type".to_string(), Value::String("tarball".to_string()));
                tb_map.insert(
                    "archive_type".to_string(),
                    Value::String(archive_type.to_string()),
                );
                tb_map.insert(
                    "install_path".to_string(),
                    Value::String(install_path.to_string()),
                );
                // Insert as table so it gets [tarball] header
                map.insert("tarball".to_string(), Value::Table(tb_map));
            }
            RepoType::Zst { arch } => {
                // Create [zst] section
                let mut zst_map = toml::map::Map::new();
                zst_map.insert("type".to_string(), Value::String("zst".to_string()));
                zst_map.insert("arch".to_string(), Value::String(arch.to_string()));
                // Insert as table so it gets [zst] header
                map.insert("zst".to_string(), Value::Table(zst_map));
            }
        }

        map.insert("url".to_string(), Value::String(self.url.to_string()));
        map.insert("enabled".to_string(), Value::Boolean(self.enabled));

        Value::Table(map)
    }

    /// Convert to TOML string with proper table headers (e.g., [rpm] instead of rpm = {...})
    pub fn to_toml_string(&self) -> String {
        let mut output = String::new();

        // Add name
        output.push_str(&format!("name = \"{}\"\n\n", self.name));

        // Add repository type section
        match &self.repo_type {
            RepoType::Deb {
                dist,
                component,
                key_url,
            } => {
                output.push_str("[deb]\n");
                output.push_str("type = \"deb\"\n");
                output.push_str(&format!("dist = \"{}\"\n", dist));
                output.push_str(&format!("component = \"{}\"\n", component));
                if let Some(key) = key_url {
                    output.push_str(&format!("key_url = \"{}\"\n", key));
                }
            }
            RepoType::Rpm { key_url } => {
                output.push_str("[rpm]\n");
                output.push_str("type = \"rpm\"\n");
                if let Some(key) = key_url {
                    output.push_str(&format!("key_url = \"{}\"\n", key));
                }
            }
            RepoType::Tarball {
                archive_type,
                install_path,
            } => {
                output.push_str("[tarball]\n");
                output.push_str("type = \"tarball\"\n");
                output.push_str(&format!("archive_type = \"{}\"\n", archive_type));
                output.push_str(&format!("install_path = \"{}\"\n", install_path));
            }
            RepoType::Zst { arch } => {
                output.push_str("[zst]\n");
                output.push_str("type = \"zst\"\n");
                output.push_str(&format!("arch = \"{}\"\n", arch));
            }
        }

        // Add common fields
        output.push_str(&format!("url = \"{}\"\n", self.url));
        output.push_str(&format!("enabled = {}\n", self.enabled));

        output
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

            RepoType::Deb {
                dist,
                component,
                key_url,
            }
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
        } else if let Some(zst) = table.get("zst") {
            let zst_table = zst.as_table().ok_or_else(|| {
                IiError::ConfigParseError("Invalid zst configuration".to_string())
            })?;

            let arch = zst_table
                .get("arch")
                .and_then(|v| v.as_str())
                .unwrap_or("x86_64")
                .to_string();

            RepoType::Zst { arch }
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

#[cfg(test)]
mod tests {
    use super::{Config, ConfigMode, RepoConfig, RepoType, ThemeName};
    use crate::core::cache::{parse_duration, parse_size};
    use crate::infra::loading_animations::LoadingAnimation;
    use crate::infra::progress::{SpinnerTheme, SpinnerType};
    use once_cell::sync::Lazy;
    use std::path::Path;
    use std::sync::Mutex;

    static ENV_LOCK: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));

    fn make_test_config(base: &std::path::Path) -> Config {
        let root = base.join("config/ii");
        let cache = base.join("cache/ii");
        let data = base.join("data/ii");

        Config {
            root_dir: root.clone(),
            repos_dir: root.join("repos.d"),
            apps_dir: root.join("apps.d"),
            system_dir: base.join("system.d"),
            user_dir: root.join("user.d"),
            cache_dir: cache.clone(),
            cache: crate::core::cache::CacheConfig {
                directory: Some(cache),
                ..crate::core::cache::CacheConfig::default()
            },
            keyrings_dir: root.join("keyrings"),
            db_path: data.join("ii.db"),
            log_path: root.join("ii.log"),
            build_root: root.join("build"),
            journal_dir: data.join("journal"),
            loading_animation: LoadingAnimation::MovingDots,
            spinner_theme: SpinnerTheme::Ocean,
            theme: ThemeName::Default,
            spinner_min_message_interval_ms: 500,
            dry_run: false,
            mode: ConfigMode::User,
            rate_limiter: std::sync::Arc::new(crate::infra::rate_limit::RateLimiter::new()),
            worker_user: "nobody".to_string(),
            max_cache_versions: 3,
            git_format_preference: None,
        }
    }

    #[test]
    fn repo_config_round_trip_preserves_deb_key_settings() {
        let repo = RepoConfig::new(
            "deb-keyed".to_string(),
            RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: Some("https://example.com/keys/deb.asc".to_string()),
            },
            "https://example.com/debian".to_string(),
        )
        .unwrap();

        let parsed = RepoConfig::from_toml("deb-keyed", &repo.to_toml()).unwrap();

        assert_eq!(parsed.name, "deb-keyed");
        assert_eq!(parsed.url, "https://example.com/debian");
        assert_eq!(parsed.enabled, repo.enabled);
        assert_eq!(
            parsed.repo_type,
            RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: Some("https://example.com/keys/deb.asc".to_string()),
            }
        );
    }

    #[test]
    fn repo_config_round_trip_preserves_rpm_key_settings() {
        let repo = RepoConfig::new(
            "rpm-keyed".to_string(),
            RepoType::Rpm {
                key_url: Some("https://example.com/keys/rpm.asc".to_string()),
            },
            "https://example.com/rpm".to_string(),
        )
        .unwrap();

        let parsed = RepoConfig::from_toml("rpm-keyed", &repo.to_toml()).unwrap();

        assert_eq!(
            parsed.repo_type,
            RepoType::Rpm {
                key_url: Some("https://example.com/keys/rpm.asc".to_string()),
            }
        );
    }

    #[test]
    fn repo_config_round_trip_preserves_tarball_install_shape() {
        let repo = RepoConfig::new(
            "tar-tools".to_string(),
            RepoType::Tarball {
                archive_type: "tar.xz".to_string(),
                install_path: "/opt/ii/apps".to_string(),
            },
            "https://example.com/tarballs".to_string(),
        )
        .unwrap();

        let parsed = RepoConfig::from_toml("tar-tools", &repo.to_toml()).unwrap();

        assert_eq!(
            parsed.repo_type,
            RepoType::Tarball {
                archive_type: "tar.xz".to_string(),
                install_path: "/opt/ii/apps".to_string(),
            }
        );
    }

    #[test]
    fn repo_config_rejects_insecure_repo_urls_for_all_cross_repo_types() {
        let deb_err = RepoConfig::new(
            "deb-insecure".to_string(),
            RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: None,
            },
            "http://example.com/debian".to_string(),
        )
        .unwrap_err();
        assert!(deb_err.to_string().contains("HTTPS"));

        let rpm_err = RepoConfig::new(
            "rpm-insecure".to_string(),
            RepoType::Rpm { key_url: None },
            "http://example.com/rpm".to_string(),
        )
        .unwrap_err();
        assert!(rpm_err.to_string().contains("HTTPS"));

        let tar_err = RepoConfig::new(
            "tar-insecure".to_string(),
            RepoType::Tarball {
                archive_type: "tar.gz".to_string(),
                install_path: "/opt".to_string(),
            },
            "http://example.com/tarballs".to_string(),
        )
        .unwrap_err();
        assert!(tar_err.to_string().contains("HTTPS"));
    }

    #[test]
    fn repo_config_from_toml_rejects_invalid_names() {
        let value = toml::from_str::<toml::Value>(
            r#"
url = "https://example.com/rpm"
[rpm]
type = "rpm"
"#,
        )
        .unwrap();

        let err = RepoConfig::from_toml("bad/name", &value).unwrap_err();
        assert!(err.to_string().contains("invalid characters"));
    }

    #[test]
    fn repo_config_from_toml_requires_url() {
        let value = toml::from_str::<toml::Value>(
            r#"
[rpm]
type = "rpm"
"#,
        )
        .unwrap();

        let err = RepoConfig::from_toml("rpm-missing-url", &value).unwrap_err();
        assert!(err.to_string().contains("Missing URL"));
    }

    #[test]
    fn repo_config_from_toml_defaults_tarball_shape_when_optional_fields_are_missing() {
        let value = toml::from_str::<toml::Value>(
            r#"
url = "https://example.com/tarballs"
[tarball]
type = "tarball"
"#,
        )
        .unwrap();

        let parsed = RepoConfig::from_toml("tar-defaults", &value).unwrap();

        assert_eq!(
            parsed.repo_type,
            RepoType::Tarball {
                archive_type: "tar.gz".to_string(),
                install_path: "/usr/local".to_string(),
            }
        );
    }

    #[test]
    fn config_modes_use_expected_root_paths() {
        let user = Config::with_mode(ConfigMode::User).unwrap();
        assert_eq!(user.mode, ConfigMode::User);
        assert!(user.root_dir.ends_with("ii"));
        assert!(user.repos_dir.ends_with("repos.d"));
        assert!(user.keyrings_dir.ends_with("keyrings"));
        assert!(user.db_path.ends_with("ii.db"));

        let system = Config::with_mode(ConfigMode::System).unwrap();
        assert_eq!(system.mode, ConfigMode::System);
        assert_eq!(system.root_dir, Path::new("/etc/ii"));
        assert_eq!(system.cache_dir, Path::new("/var/cache/ii"));
        assert_eq!(system.keyrings_dir, Path::new("/etc/ii/keyrings"));
    }

    #[test]
    fn ensure_directories_creates_user_mode_structure() {
        let temp = tempfile::tempdir().unwrap();
        let config = make_test_config(temp.path());

        config.ensure_directories().unwrap();

        assert!(config.root_dir.exists());
        assert!(config.repos_dir.exists());
        assert!(config.apps_dir.exists());
        assert!(config.user_dir.exists());
        assert!(config.keyrings_dir.exists());
        assert!(config.build_root.exists());
        assert!(config.journal_dir.exists());
        assert!(config.db_path.parent().unwrap().exists());
    }

    #[test]
    fn spinner_options_reflect_runtime_config_values() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.set_loading_animation(LoadingAnimation::Typing);
        config.set_spinner_theme(SpinnerTheme::Ember);
        config.set_spinner_min_message_interval_ms(275);

        let options = config.spinner_options();

        assert!(matches!(options.spinner_type, SpinnerType::Typing));
        assert!(matches!(options.theme, SpinnerTheme::Ember));
        assert_eq!(
            options.min_message_interval,
            std::time::Duration::from_millis(275)
        );
    }

    #[test]
    fn save_and_load_main_config_round_trips_runtime_settings() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.ensure_directories().unwrap();
        config.set_loading_animation(LoadingAnimation::Typing);
        config.set_spinner_theme(SpinnerTheme::Mono);
        config.set_theme(ThemeName::Light);
        config.set_spinner_min_message_interval_ms(900);
        config.set_dry_run(true);
        config.worker_user = "ii-worker".to_string();
        config.git_format_preference = Some("tar.gz".to_string());
        config.cache.directory = Some(temp.path().join("custom-cache"));
        config.cache.download_ttl = parse_duration("2d").unwrap();
        config.cache.git_metadata_ttl = parse_duration("2h").unwrap();
        config.cache.repo_metadata_ttl = parse_duration("4h").unwrap();
        config.cache.auto_cleanup = false;
        config.cache.auto_cleanup_threshold = parse_size("600MB").unwrap();
        config.cache.max_cache_size = parse_size("3GB").unwrap();
        config.sync_cache_dir();

        config.save_main_config().unwrap();

        let mut loaded = make_test_config(temp.path());
        loaded.load_main_config().unwrap();

        assert_eq!(loaded.loading_animation(), LoadingAnimation::Typing);
        assert!(matches!(loaded.spinner_theme(), SpinnerTheme::Mono));
        assert_eq!(loaded.theme(), ThemeName::Light);
        assert_eq!(loaded.spinner_min_message_interval_ms(), 900);
        assert!(loaded.dry_run());
        assert_eq!(loaded.worker_user, "ii-worker");
        assert_eq!(loaded.git_format_preference(), Some("tar.gz"));
        assert_eq!(loaded.cache.download_ttl, parse_duration("2d").unwrap());
        assert_eq!(loaded.cache.git_metadata_ttl, parse_duration("2h").unwrap());
        assert_eq!(
            loaded.cache.repo_metadata_ttl,
            parse_duration("4h").unwrap()
        );
        assert!(!loaded.cache.auto_cleanup);
        assert_eq!(
            loaded.cache.auto_cleanup_threshold,
            parse_size("600MB").unwrap()
        );
        assert_eq!(loaded.cache.max_cache_size, parse_size("3GB").unwrap());
        assert!(loaded.cache_dir.ends_with("custom-cache"));
    }

    #[test]
    fn load_main_config_ignores_invalid_runtime_values_and_clamps_interval() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.ensure_directories().unwrap();

        std::fs::write(
            config.root_dir.join("ii.conf"),
            r#"
loading_animation = "not-real"
dry_run = true
worker_user = "worker-a"

[spinner]
theme = "also-invalid"
min_message_interval_ms = 5
"#,
        )
        .unwrap();

        config.load_main_config().unwrap();

        assert_eq!(config.loading_animation(), LoadingAnimation::MovingDots);
        assert!(matches!(config.spinner_theme(), SpinnerTheme::Ocean));
        assert_eq!(config.spinner_min_message_interval_ms(), 50);
        assert!(config.dry_run());
        assert_eq!(config.worker_user, "worker-a");
    }

    #[test]
    fn load_theme_from_config_toml() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.ensure_directories().unwrap();

        std::fs::write(
            config.root_dir.join("config.toml"),
            r#"
[theme]
name = "dark"
"#,
        )
        .unwrap();

        config.load_main_config().unwrap();
        assert_eq!(config.theme(), ThemeName::Dark);
    }

    #[test]
    fn config_file_theme_overrides_env_theme() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("II_THEME", "monochrome");

        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.ensure_directories().unwrap();

        std::fs::write(
            config.root_dir.join("config.toml"),
            r#"
[theme]
name = "light"
"#,
        )
        .unwrap();

        config.load_main_config().unwrap();
        assert_eq!(config.theme(), ThemeName::Light);

        std::env::remove_var("II_THEME");
    }

    #[test]
    fn cache_env_overrides_are_applied() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("II_CACHE_DIR", "/tmp/ii-cache-override");
        std::env::set_var("II_CACHE_DOWNLOAD_TTL", "3d");
        std::env::set_var("II_CACHE_AUTO_CLEANUP", "false");
        std::env::set_var("II_CACHE_AUTO_CLEANUP_THRESHOLD", "700MB");

        let temp = tempfile::tempdir().unwrap();
        let mut config = make_test_config(temp.path());
        config.apply_cache_env_overrides().unwrap();

        assert_eq!(config.cache_dir, Path::new("/tmp/ii-cache-override"));
        assert_eq!(config.cache.download_ttl, parse_duration("3d").unwrap());
        assert!(!config.cache.auto_cleanup);
        assert_eq!(
            config.cache.auto_cleanup_threshold,
            parse_size("700MB").unwrap()
        );

        std::env::remove_var("II_CACHE_DIR");
        std::env::remove_var("II_CACHE_DOWNLOAD_TTL");
        std::env::remove_var("II_CACHE_AUTO_CLEANUP");
        std::env::remove_var("II_CACHE_AUTO_CLEANUP_THRESHOLD");
    }
}

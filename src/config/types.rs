//! Configuration data types for ii.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use toml::Value;
use url::Url;

use crate::cli::output::OutputStyle;
use crate::cli::theme::ThemeName;
use crate::core::cache::CacheConfig as RuntimeCacheConfig;
use crate::core::errors::{IiError, Result};
use crate::infra::loading_animations::LoadingAnimation;
use crate::infra::progress::{SpinnerOptions, SpinnerTheme};

use super::policy::PackagePolicy;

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
    pub output_style: OutputStyle,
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
    /// Package and path blocklist policy (empty = no restrictions)
    pub policy: PackagePolicy,
    pub verification: crate::infra::verification::VerificationOptions,
}

impl Config {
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
    /// Set CLI output style.
    pub fn set_output_style(&mut self, style: OutputStyle) {
        self.output_style = style;
    }
    /// Get CLI output style.
    pub fn output_style(&self) -> OutputStyle {
        self.output_style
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
            output_style: OutputStyle::Polished,
            spinner_min_message_interval_ms: 500,
            dry_run: false,
            mode: ConfigMode::User,
            rate_limiter: std::sync::Arc::new(crate::infra::rate_limit::RateLimiter::new()),
            worker_user: "nobody".to_string(),
            max_cache_versions: 3,
            git_format_preference: None,
            policy: PackagePolicy::default(),
            verification: Default::default(),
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
    /// Allow unsigned repository metadata (opt-in only; default false).
    #[serde(default)]
    pub allow_unsigned: bool,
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
            allow_unsigned: false,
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
        if self.allow_unsigned {
            map.insert("allow_unsigned".to_string(), Value::Boolean(true));
        }

        Value::Table(map)
    }

    /// Convert to TOML string with proper table headers (e.g., [rpm] instead of rpm = {...})
    ///
    /// Root-level fields (`name`, `url`, `enabled`, …) MUST appear before any
    /// `[type]` table header. In TOML, keys after `[rpm]` belong to that table,
    /// so writing `url` after `[rpm]` made `from_toml` fail with "Missing URL".
    pub fn to_toml_string(&self) -> String {
        let mut output = String::new();

        // Root-level fields first (required for load/sync/enable).
        output.push_str(&format!("name = \"{}\"\n", self.name));
        output.push_str(&format!("url = \"{}\"\n", self.url));
        output.push_str(&format!("enabled = {}\n", self.enabled));
        if self.allow_unsigned {
            output.push_str("allow_unsigned = true\n");
        }
        output.push('\n');

        // Type-specific section after root keys.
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

        let allow_unsigned = table
            .get("allow_unsigned")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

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
            allow_unsigned,
        })
    }
}

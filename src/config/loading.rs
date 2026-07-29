//! Configuration loading, saving, and override application.

use std::fs;
use std::path::PathBuf;
use toml::Value;

use crate::cli::output::OutputStyle;
use crate::cli::theme::ThemeName;
use crate::core::cache::{parse_duration, parse_size, CacheConfig as RuntimeCacheConfig};
use crate::core::errors::{IiError, Result};
use crate::core::IoResultExt;
use crate::infra::loading_animations::LoadingAnimation;
use crate::infra::progress::SpinnerTheme;

use super::types::Config;

impl Config {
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

        if let Some(output_value) = table.get("output") {
            let output = output_value
                .as_table()
                .ok_or_else(|| IiError::ConfigParseError("Invalid [output] table".to_string()))?;
            if let Some(style_value) = output.get("style") {
                let style = style_value.as_str().ok_or_else(|| {
                    IiError::ConfigParseError(
                        "Invalid [output].style: expected a string".to_string(),
                    )
                })?;
                let parsed_style = style.parse::<OutputStyle>().map_err(|error| {
                    IiError::ConfigParseError(format!("Invalid [output].style: {}", error))
                })?;
                self.set_output_style(parsed_style);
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

        if let Some(policy_table) = table.get("policy").and_then(|v| v.as_table()) {
            self.policy = super::policy::PackagePolicy::from_toml_table(policy_table)?;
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
        let mut output = toml::map::Map::new();
        output.insert(
            "style".to_string(),
            Value::String(self.output_style().to_string()),
        );
        table.insert("output".to_string(), Value::Table(output));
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

        if !self.policy.is_empty() {
            let mut policy = toml::map::Map::new();
            if !self.policy.banned_packages.is_empty() {
                policy.insert(
                    "banned_packages".to_string(),
                    Value::Array(
                        self.policy
                            .banned_packages
                            .iter()
                            .map(|s| Value::String(s.clone()))
                            .collect(),
                    ),
                );
            }
            if !self.policy.banned_paths.is_empty() {
                policy.insert(
                    "banned_paths".to_string(),
                    Value::Array(
                        self.policy
                            .banned_paths
                            .iter()
                            .filter_map(|p| p.to_str().map(|s| Value::String(s.to_string())))
                            .collect(),
                    ),
                );
            }
            table.insert("policy".to_string(), Value::Table(policy));
        }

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
    /// Apply the output style selected for this invocation.
    pub fn apply_output_style_cli_override(&mut self, style: Option<OutputStyle>) {
        if let Some(style) = style {
            self.set_output_style(style);
        }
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
    if secs == 0 {
        return "0s".to_string();
    }
    if secs.is_multiple_of(24 * 60 * 60) {
        return format!("{}d", secs / (24 * 60 * 60));
    }
    if secs.is_multiple_of(60 * 60) {
        return format!("{}h", secs / (60 * 60));
    }
    if secs.is_multiple_of(60) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn format_duration_zero_returns_seconds() {
        assert_eq!(format_duration(Duration::from_secs(0)), "0s");
    }

    #[test]
    fn format_duration_nonzero_divisible_by_day() {
        assert_eq!(format_duration(Duration::from_secs(2 * 86400)), "2d");
    }

    #[test]
    fn format_duration_nonzero_divisible_by_hour() {
        assert_eq!(format_duration(Duration::from_secs(3600)), "1h");
    }

    #[test]
    fn format_duration_nonzero_divisible_by_minute() {
        assert_eq!(format_duration(Duration::from_secs(120)), "2m");
    }

    #[test]
    fn format_duration_remainder_seconds() {
        assert_eq!(format_duration(Duration::from_secs(45)), "45s");
    }
}

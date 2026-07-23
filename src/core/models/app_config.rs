//! App customization configuration for cross-distro packages
//!
//! This module provides functionality for managing customizations for installed
//! cross-distro packages, including custom names, desktop files, and hooks.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::IoResultExt;

/// Hook type for package operations
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HookType {
    /// Pre-installation hook (scaffold only, not implemented yet)
    Pre,
    /// Post-installation hook
    Post,
}

impl std::fmt::Display for HookType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HookType::Pre => write!(f, "pre"),
            HookType::Post => write!(f, "post"),
        }
    }
}

/// Hook configuration for a package
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookConfig {
    /// Type of hook (pre or post)
    #[serde(rename = "type")]
    pub hook_type: HookType,
    /// Path to the hook script
    pub script_path: String,
    /// Whether the hook is enabled
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_enabled() -> bool {
    true
}

/// App customization configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Package name
    pub package_name: String,
    /// Custom display name (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_name: Option<String>,
    /// Custom desktop file path (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_desktop: Option<String>,
    /// Post-installation hook (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post_hook: Option<HookConfig>,
    /// Pre-installation hook (scaffold only, not implemented yet)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pre_hook: Option<HookConfig>,
}

impl AppConfig {
    /// Create a new app config for a package
    pub fn new(package_name: String) -> Self {
        Self {
            package_name,
            custom_name: None,
            custom_desktop: None,
            post_hook: None,
            pre_hook: None,
        }
    }

    /// Check if this config has any customizations
    pub fn has_customizations(&self) -> bool {
        self.custom_name.is_some()
            || self.custom_desktop.is_some()
            || self.post_hook.is_some()
            || self.pre_hook.is_some()
    }

    /// Set custom name
    pub fn with_custom_name(mut self, name: String) -> Self {
        self.custom_name = Some(name);
        self
    }

    /// Set custom desktop file
    pub fn with_custom_desktop(mut self, desktop: String) -> Self {
        self.custom_desktop = Some(desktop);
        self
    }

    /// Set post hook
    pub fn with_post_hook(mut self, hook: HookConfig) -> Self {
        self.post_hook = Some(hook);
        self
    }

    /// Set pre hook (scaffold only)
    pub fn with_pre_hook(mut self, hook: HookConfig) -> Self {
        self.pre_hook = Some(hook);
        self
    }
}

/// Configuration category for organizing configs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigCategory {
    /// User-installed applications
    Apps,
    /// System packages (native packages)
    System,
    /// User packages (cross-distro, flatpak, etc.)
    User,
}

impl ConfigCategory {
    /// Get the directory name for this category
    pub fn dir_name(&self) -> &'static str {
        match self {
            ConfigCategory::Apps => "apps.d",
            ConfigCategory::System => "system.d",
            ConfigCategory::User => "user.d",
        }
    }
}

/// Manager for app customization configurations
pub struct AppConfigManager {
    config_dir: PathBuf,
    category: ConfigCategory,
}

impl AppConfigManager {
    /// Create a new AppConfigManager for apps (default)
    pub fn new(config: &Config) -> Result<Self> {
        Self::with_category(config, ConfigCategory::Apps)
    }

    /// Create a new AppConfigManager for a specific category
    pub fn with_category(config: &Config, category: ConfigCategory) -> Result<Self> {
        let config_dir = match category {
            ConfigCategory::Apps => config.apps_dir.clone(),
            ConfigCategory::System => config.system_dir.clone(),
            ConfigCategory::User => config.user_dir.clone(),
        };
        fs::create_dir_all(&config_dir).to_io_result()?;
        Ok(Self {
            config_dir,
            category,
        })
    }

    /// Get the config file path for a package (uses .conf extension).
    /// Validates `package_name` to reject path traversal and invalid characters.
    pub fn config_path(&self, package_name: &str) -> Result<PathBuf> {
        crate::validation::InputValidator::validate_package_name(package_name)?;
        Ok(self.config_dir.join(format!("{}.conf", package_name)))
    }

    /// Load app config for a package
    pub fn load(&self, package_name: &str) -> Result<Option<AppConfig>> {
        let path = self.config_path(package_name)?;

        if !path.exists() {
            return Ok(None);
        }

        let content = fs::read_to_string(&path).to_io_result()?;
        let config: AppConfig = toml::from_str(&content)
            .map_err(|e| IiError::ConfigParseError(format!("Failed to parse app config: {}", e)))?;

        Ok(Some(config))
    }

    /// Save app config for a package
    pub fn save(&self, config: &AppConfig) -> Result<()> {
        let path = self.config_path(&config.package_name)?;
        let content = toml::to_string_pretty(config).map_err(|e| {
            IiError::ConfigSaveError(format!("Failed to serialize app config: {}", e))
        })?;
        fs::write(&path, content).to_io_result()?;
        tracing::info!("Saved app config for package: {}", config.package_name);
        Ok(())
    }

    /// Delete app config for a package
    pub fn delete(&self, package_name: &str) -> Result<()> {
        let path = self.config_path(package_name)?;
        if !path.exists() {
            return Err(IiError::ConfigParseError(format!(
                "No config found for package: {}",
                package_name
            )));
        }
        fs::remove_file(&path).to_io_result()?;
        tracing::info!("Deleted app config for package: {}", package_name);
        Ok(())
    }

    /// List all packages with customizations
    pub fn list(&self) -> Result<Vec<AppConfig>> {
        let mut configs = Vec::new();

        if !self.config_dir.exists() {
            return Ok(configs);
        }

        for entry in fs::read_dir(&self.config_dir).to_io_result()? {
            let entry = entry.to_io_result()?;
            let path = entry.path();

            if path.extension().and_then(|e| e.to_str()) == Some("conf") {
                if let Some(name) = path.file_stem().and_then(|n| n.to_str()) {
                    if let Some(config) = self.load(name)? {
                        configs.push(config);
                    }
                }
            }
        }

        configs.sort_by(|a, b| a.package_name.cmp(&b.package_name));
        Ok(configs)
    }

    /// Check if a package has customizations
    pub fn has_config(&self, package_name: &str) -> bool {
        self.config_path(package_name)
            .map(|p| p.exists())
            .unwrap_or(false)
    }

    /// Get the category this manager is handling
    pub fn category(&self) -> ConfigCategory {
        self.category
    }

    /// Get the config directory path
    pub fn config_dir(&self) -> &PathBuf {
        &self.config_dir
    }
}

/// Hook execution result
#[derive(Debug, Clone)]
pub struct HookResult {
    pub hook_type: HookType,
    pub success: bool,
    pub output: String,
}

/// Execute a hook script
pub fn execute_hook(hook: &HookConfig, install_dir: &Path) -> Result<HookResult> {
    let script_path = PathBuf::from(&hook.script_path);

    if !script_path.exists() {
        return Err(IiError::PackageOperationFailed(format!(
            "Hook script not found: {}",
            script_path.display()
        )));
    }

    if !hook.enabled {
        tracing::info!("Hook is disabled, skipping: {}", hook.hook_type);
        return Ok(HookResult {
            hook_type: hook.hook_type.clone(),
            success: true,
            output: "Hook is disabled, skipped".to_string(),
        });
    }

    // When running as root (e.g. sudo ii), refuse untrusted hook scripts
    if crate::security::Security::is_root() {
        crate::security::Security::ensure_script_trusted_for_root(&script_path)?;
    }

    tracing::info!(
        "Executing {} hook: {}",
        hook.hook_type,
        script_path.display()
    );

    let output = std::process::Command::new("sh")
        .arg(&script_path)
        .env("II_INSTALL_DIR", install_dir.to_string_lossy().as_ref())
        .env("II_HOOK_TYPE", hook.hook_type.to_string())
        .output()
        .map_err(|e| IiError::CommandFailed(format!("Failed to execute hook: {}", e)))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let combined_output = format!("{}\n{}", stdout, stderr);

    let success = output.status.success();

    if success {
        tracing::info!("{} hook executed successfully", hook.hook_type);
    } else {
        tracing::warn!(
            "{} hook failed with exit code: {:?}",
            hook.hook_type,
            output.status.code()
        );
    }

    Ok(HookResult {
        hook_type: hook.hook_type.clone(),
        success,
        output: combined_output,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_config_new() {
        let config = AppConfig::new("test-package".to_string());
        assert_eq!(config.package_name, "test-package");
        assert!(!config.has_customizations());
    }

    #[test]
    fn test_app_config_with_customizations() {
        let config = AppConfig::new("test-package".to_string())
            .with_custom_name("Test App".to_string())
            .with_custom_desktop("/path/to/custom.desktop".to_string());

        assert!(config.has_customizations());
        assert_eq!(config.custom_name, Some("Test App".to_string()));
        assert_eq!(
            config.custom_desktop,
            Some("/path/to/custom.desktop".to_string())
        );
    }

    #[test]
    fn config_path_rejects_path_traversal() {
        let dir = tempfile::tempdir().unwrap();
        let config = Config {
            apps_dir: dir.path().join("apps.d"),
            ..Config::default()
        };
        let manager = AppConfigManager::new(&config).unwrap();
        let result = manager.config_path("../../etc/evil");
        assert!(result.is_err());
    }

    #[test]
    fn ensure_script_trusted_helper_rejects_non_root_owner() {
        // As non-root, a user-owned script must fail the root trust check
        if crate::security::Security::is_root() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("hook.sh");
        std::fs::write(&script, "#!/bin/sh\ntrue\n").unwrap();
        let result = crate::security::Security::ensure_script_trusted_for_root(&script);
        assert!(matches!(result, Err(IiError::PrivilegeViolation { .. })));
    }
}

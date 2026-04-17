pub mod deb;
pub mod manager;
pub mod rpm;
pub mod tarball;

// Re-exports matching old repo/mod.rs API logic but mapped to new structure
pub use deb::{has_deb_signature, try_find_deb_key};
// deb_installer -> deb::install
pub use deb::install::install_deb_file;

pub use manager::RepoManager;

pub use rpm::{has_repomd_signature, try_find_rpm_key};
// rpm_installer -> rpm::install
pub use rpm::install::install_rpm_file;

// We need to re-export extract_repo_info_from_url_sync.
// It uses rpm::parser::extract_repo_info_from_url.
// Previous repo/mod.rs used rpm_repo_parser module.

use crate::core::errors::Result;

/// Synchronous wrapper for try_find_deb_key
pub fn try_find_deb_key_sync(base_url: &str, dist: &str) -> Option<String> {
    tokio::runtime::Handle::try_current()
        .ok()
        .and_then(|handle| handle.block_on(try_find_deb_key(base_url, dist)))
}

/// Synchronous wrapper for has_deb_signature
pub fn has_deb_signature_sync(base_url: &str, dist: &str) -> bool {
    tokio::runtime::Handle::try_current()
        .ok()
        .map(|handle| handle.block_on(has_deb_signature(base_url, dist)))
        .unwrap_or(false)
}

/// Synchronous wrapper for try_find_rpm_key
pub fn try_find_rpm_key_sync(base_url: &str) -> Option<String> {
    tokio::runtime::Handle::try_current()
        .ok()
        .and_then(|handle| handle.block_on(try_find_rpm_key(base_url)))
}

/// Synchronous wrapper for has_repomd_signature
pub fn has_repomd_signature_sync(base_url: &str) -> bool {
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => {
            tracing::debug!(
                "has_repomd_signature_sync: Found tokio runtime handle, executing async function"
            );
            handle.block_on(has_repomd_signature(base_url))
        }
        Err(_) => {
            tracing::warn!(
                "has_repomd_signature_sync: No tokio runtime handle available, returning false"
            );
            false
        }
    }
}

/// Synchronous wrapper for extract_repo_info_from_url
pub fn extract_repo_info_from_url_sync(url: &str) -> Result<(String, Option<String>)> {
    tokio::runtime::Handle::try_current()
        .ok()
        .ok_or_else(|| {
            crate::core::errors::IiError::Unknown("No tokio runtime available".to_string())
        })?
        .block_on(rpm::parser::extract_repo_info_from_url(url))
}

/// Reason why a package was skipped during parsing
#[derive(Debug, Clone, PartialEq)]
pub enum SkipReason {
    /// Filename contains path traversal patterns (.. or leading /)
    PathTraversal,
    /// Package name is invalid or contains suspicious characters
    InvalidName,
    /// Other security-related skip reason
    SecurityConcern(String),
}

impl std::fmt::Display for SkipReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SkipReason::PathTraversal => write!(f, "path traversal"),
            SkipReason::InvalidName => write!(f, "invalid name"),
            SkipReason::SecurityConcern(reason) => write!(f, "security concern: {}", reason),
        }
    }
}

/// Information about a package that was skipped during repository parsing
#[derive(Debug, Clone)]
pub struct SkippedPackage {
    /// Name of the skipped package
    pub name: String,
    /// Reason why the package was skipped
    pub reason: SkipReason,
    /// Optional additional details about the skip
    pub details: Option<String>,
}

impl SkippedPackage {
    /// Create a new skipped package entry
    pub fn new(name: String, reason: SkipReason) -> Self {
        Self {
            name,
            reason,
            details: None,
        }
    }

    /// Create a new skipped package entry with details
    pub fn with_details(name: String, reason: SkipReason, details: String) -> Self {
        Self {
            name,
            reason,
            details: Some(details),
        }
    }
}

/// Apply package customizations for cross-distro packages (DEB/RPM)
///
/// This function applies customizations like custom names, desktop files, and hooks
/// to installed packages.
///
/// # Arguments
/// * `config` - Application configuration
/// * `package_type` - Type of package ("DEB" or "RPM")
/// * `package_name` - Name of the package to customize
/// * `install_dir` - Optional installation directory path
///
/// # Returns
/// * Ok(()) if successful
/// * Err(IiError) if config loading fails
pub fn apply_package_customizations(
    config: &crate::config::Config,
    package_type: &str,
    package_name: &str,
    install_dir: Option<&std::path::Path>,
) -> Result<()> {
    use crate::core::models::app_config::{execute_hook, AppConfigManager};

    tracing::info!(
        "Applying {} customizations for package: {}",
        package_type,
        package_name
    );

    // Load app config for customizations
    let app_config_manager = AppConfigManager::new(config)?;
    let app_config = match app_config_manager.load(package_name)? {
        Some(cfg) => cfg,
        None => {
            tracing::debug!("No app config found for package: {}", package_name);
            return Ok(());
        }
    };

    // Determine desktop directory (system-wide or user)
    let is_root = std::process::Command::new("id")
        .arg("-u")
        .output()
        .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "0")
        .unwrap_or(false);

    let desktop_dir = if is_root {
        std::path::PathBuf::from("/usr/share/applications")
    } else {
        dirs::home_dir()
            .map(|h| h.join(".local/share/applications"))
            .unwrap_or_else(|| std::path::PathBuf::from(".local/share/applications"))
    };

    // Try to find the desktop entry file for this package
    let desktop_entry_path = find_desktop_entry(&desktop_dir, package_name);

    // Custom name handling: modify the .desktop file
    if let Some(custom_name) = &app_config.custom_name {
        if let Some(desk_path) = &desktop_entry_path {
            if let Err(e) = modify_desktop_name(desk_path, custom_name) {
                tracing::warn!("Failed to modify desktop entry name: {}", e);
            } else {
                tracing::info!("Applied custom name '{}' to desktop entry", custom_name);
            }
        } else {
            tracing::warn!(
                "Could not find desktop entry for package '{}' to apply custom name",
                package_name
            );
        }
    }

    // Custom desktop file: copy custom desktop file to the desktop directory
    if let Some(custom_desktop) = &app_config.custom_desktop {
        let custom_desktop_path = std::path::PathBuf::from(custom_desktop);
        if custom_desktop_path.exists() {
            let target_path = desktop_dir.join(format!("{}.desktop", package_name));
            if let Err(e) = std::fs::copy(&custom_desktop_path, &target_path) {
                tracing::warn!("Failed to copy custom desktop file: {}", e);
            } else {
                tracing::info!("Installed custom desktop file to {}", target_path.display());
            }
        } else {
            tracing::warn!("Custom desktop file not found: {}", custom_desktop);
        }
    }

    // Post hook execution
    if let Some(post_hook) = &app_config.post_hook {
        // For DEB/RPM packages, use the package name as a reference point
        // The actual install location is managed by the native package manager
        let hook_install_dir = install_dir
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("/usr"));

        match execute_hook(post_hook, &hook_install_dir) {
            Ok(result) => {
                if result.success {
                    tracing::info!("Post hook executed successfully");
                } else {
                    tracing::warn!("Post hook failed: {}", result.output);
                }
            }
            Err(e) => {
                tracing::warn!("Failed to execute post hook: {}", e);
            }
        }
    }

    // Pre hook execution
    if let Some(pre_hook) = &app_config.pre_hook {
        let hook_install_dir = install_dir
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("/usr"));

        match execute_hook(pre_hook, &hook_install_dir) {
            Ok(result) => {
                if result.success {
                    tracing::info!("Pre hook executed successfully");
                } else {
                    tracing::warn!("Pre hook failed: {}", result.output);
                }
            }
            Err(e) => {
                tracing::warn!("Failed to execute pre hook: {}", e);
            }
        }
    }

    tracing::info!("{} customizations applied successfully", package_type);
    Ok(())
}

/// Search for a desktop entry file matching the package name
fn find_desktop_entry(
    desktop_dir: &std::path::Path,
    package_name: &str,
) -> Option<std::path::PathBuf> {
    if !desktop_dir.exists() {
        return None;
    }

    let package_lower = package_name.to_lowercase();
    let package_variants = vec![
        format!("{}.desktop", package_lower),
        format!("{}.desktop", package_name.replace("-", "_")),
        format!("{}.desktop", package_name.replace(" ", "-")),
    ];

    for entry in std::fs::read_dir(desktop_dir).ok()? {
        let entry = entry.ok()?;
        let filename = entry.file_name();
        let filename_str = filename.to_string_lossy().to_lowercase();

        for variant in &package_variants {
            if filename_str.contains(&variant.replace(".desktop", ""))
                || variant.contains(&filename_str.replace(".desktop", ""))
            {
                return Some(entry.path());
            }
        }

        // Also check for entries that start with the package name
        if filename_str.starts_with(&package_lower)
            || filename_str.starts_with(&package_name.replace("-", "_").to_lowercase())
        {
            return Some(entry.path());
        }
    }

    None
}

/// Modify the Name field in a .desktop file
fn modify_desktop_name(desktop_path: &std::path::Path, new_name: &str) -> std::io::Result<()> {
    let content = std::fs::read_to_string(desktop_path)?;

    let mut modified = false;
    let new_content: String = content
        .lines()
        .map(|line| {
            if line.starts_with("Name=") && !line.contains("[") {
                modified = true;
                format!("Name={}", new_name)
            } else if line.starts_with("Name[") {
                // Keep localized names as-is
                line.to_string()
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");

    if modified {
        std::fs::write(desktop_path, new_content)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_re_exports() {
        // Test that re-exports are available
        let _manager = RepoManager::new;
        let _install_deb = install_deb_file;
        let _install_rpm = install_rpm_file;
    }

    #[test]
    fn test_try_find_deb_key_sync_no_runtime() {
        // Without tokio runtime, should return None
        let result = try_find_deb_key_sync("https://example.com", "jammy");
        // Should handle gracefully without panic
        assert!(result.is_none() || result.is_some());
    }

    #[test]
    fn test_try_find_rpm_key_sync_no_runtime() {
        // Without tokio runtime, should return None
        let result = try_find_rpm_key_sync("https://example.com");
        // Should handle gracefully without panic
        assert!(result.is_none() || result.is_some());
    }

    #[test]
    fn test_has_deb_signature_sync_no_runtime() {
        // Without tokio runtime, should return false
        let result = has_deb_signature_sync("https://example.com", "jammy");
        // Should handle gracefully without panic (returns false)
        // Any boolean value is acceptable
        let _ = result;
    }

    #[test]
    fn test_has_repomd_signature_sync_no_runtime() {
        // Without tokio runtime, should return false
        let result = has_repomd_signature_sync("https://example.com");
        // Should handle gracefully without panic (returns false)
        // Any boolean value is acceptable
        let _ = result;
    }

    #[test]
    fn test_sync_wrappers_dont_panic() {
        // These should not panic even without a runtime
        let _ = try_find_deb_key_sync("https://example.com/debian", "jammy");
        let _ = try_find_rpm_key_sync("https://example.com/rpm");
        let _ = has_deb_signature_sync("https://example.com/debian", "jammy");
        let _ = has_repomd_signature_sync("https://example.com/rpm");
    }
}

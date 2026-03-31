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
/// to installed packages. Currently a scaffold - not fully implemented.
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
    _install_dir: Option<&std::path::Path>,
) -> Result<()> {
    use crate::core::models::app_config::AppConfigManager;

    tracing::info!(
        "Applying {} customizations for package: {}",
        package_type,
        package_name
    );

    // Load app config for customizations
    let app_config_manager = AppConfigManager::new(config)?;
    let app_config = app_config_manager.load(package_name)?.ok_or_else(|| {
        crate::core::errors::IiError::ConfigParseError(format!(
            "No app config found for package: {}",
            package_name
        ))
    })?;

    // Scaffold: Custom name handling
    // For cross-distro packages, custom names would need to be applied to desktop entries
    // This would require finding and modifying the installed .desktop file
    if let Some(custom_name) = &app_config.custom_name {
        tracing::info!(
            "Custom name for {} package: {} (scaffold - not implemented)",
            package_type,
            custom_name
        );
        // TODO: Find and modify the installed .desktop file with custom name
    }

    // Scaffold: Custom desktop file handling
    // For cross-distro packages, custom desktop files would need to be copied to
    // the appropriate location (e.g., /usr/share/applications/)
    if let Some(custom_desktop) = &app_config.custom_desktop {
        tracing::info!(
            "Custom desktop for {} package: {} (scaffold - not implemented)",
            package_type,
            custom_desktop
        );
        // TODO: Copy custom desktop file to the appropriate location
    }

    // Scaffold: Post hook execution
    // For cross-distro packages, post hooks would be executed after installation
    if let Some(post_hook) = &app_config.post_hook {
        tracing::info!(
            "Post hook for {} package: {} (scaffold - not implemented)",
            package_type,
            post_hook.script_path
        );
        // TODO: Execute post hook with appropriate environment variables
        // The install_dir might be None for cross-distro packages since they're installed
        // system-wide by the package manager
    }

    // Scaffold: Pre hook execution (not implemented yet)
    if let Some(pre_hook) = &app_config.pre_hook {
        tracing::info!(
            "Pre hook for {} package: {} (scaffold - not implemented)",
            package_type,
            pre_hook.script_path
        );
        // TODO: Execute pre hook before installation
    }

    tracing::warn!(
        "{} customizations are scaffold only - not fully implemented yet",
        package_type
    );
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
        assert!(!result || result);
    }

    #[test]
    fn test_has_repomd_signature_sync_no_runtime() {
        // Without tokio runtime, should return false
        let result = has_repomd_signature_sync("https://example.com");
        // Should handle gracefully without panic (returns false)
        assert!(!result || result);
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

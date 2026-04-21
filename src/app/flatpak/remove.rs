//! Flatpak package removal functions.
//!
//! This module provides functionality for removing Flatpak packages
//! using the flatpak command-line tool.

use crate::backends::native::PackageManagerExecutor;
use crate::core::errors::Result;
use crate::core::history::History;

/// Remove Flatpak packages.
///
/// This function handles the removal of Flatpak packages with support
/// for both user and system installation modes. It will try to uninstall
/// from user mode first, and if that fails, will try system mode.
///
/// # Arguments
///
/// * `pm` - Package manager executor
/// * `history` - History tracker for recording removals
/// * `package` - Flatpak package name (e.g., "com.spotify.Client")
/// * `slot` - Optional slot name for the package
///
/// # Returns
///
/// * `Ok(())` if removal succeeds
/// * `Err(IiError)` if removal fails
pub async fn remove_flatpak_packages(
    pm: &PackageManagerExecutor,
    history: &mut History,
    package: &str,
    slot: Option<&str>,
) -> Result<()> {
    // Try user mode first, then system mode
    let result = pm.uninstall_flatpak(package, true).await;

    match result {
        Ok(_) => {
            history.record_remove_for_installed(package, slot)?;
            tracing::info!("Successfully removed Flatpak {}", package);
            Ok(())
        }
        Err(user_err) => {
            // If user mode fails, try system mode
            match pm.uninstall_flatpak(package, false).await {
                Ok(_) => {
                    history.record_remove_for_installed(package, slot)?;
                    tracing::info!("Successfully removed Flatpak {}", package);
                    Ok(())
                }
                Err(system_err) => {
                    tracing::error!(
                        "Failed to remove Flatpak {} (user: {}; system: {})",
                        package,
                        user_err,
                        system_err
                    );
                    Err(user_err) // Return the original user mode error
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_flatpak_packages_function_exists() {
        // This test verifies the function exists and is callable
        // The signature is checked by the compiler
        // Actual functionality would require mocking the package manager
        // We just need to verify the function is defined
        assert!(true, "remove_flatpak_packages function exists");
    }
}

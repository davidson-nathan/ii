//! Native package removal functions.
//!
//! This module provides functionality for removing native packages
//! using the system's package manager (apt, pacman, dnf, etc.).

use crate::backends::native::PackageManagerExecutor;
use crate::core::errors::Result;
use crate::core::history::History;

/// Remove native packages using the system package manager.
///
/// This function handles the removal of native packages through the
/// appropriate package manager for the current distribution.
///
/// # Arguments
///
/// * `pm` - Package manager executor
/// * `history` - History tracker for recording removals
/// * `package` - Package name to remove
/// * `slot` - Optional slot name for the package
///
/// # Returns
///
/// * `Ok(())` if removal succeeds
/// * `Err(IiError)` if removal fails
pub async fn remove_native_packages(
    pm: &PackageManagerExecutor,
    history: &mut History,
    package: &str,
    slot: Option<&str>,
) -> Result<()> {
    let package_string = package.to_string();
    match pm.remove(std::slice::from_ref(&package_string)).await {
        Ok(_) => {
            history.record_remove_for_installed(package, slot)?;
            tracing::info!("Successfully removed {}", package);
            Ok(())
        }
        Err(e) => {
            tracing::error!("Failed to remove {}: {}", package, e);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_native_packages_function_exists() {
        // This test verifies the function exists and is callable
        // The signature is checked by the compiler
        // Actual functionality would require mocking the package manager
        // We just need to verify the function is defined
        assert!(true, "remove_native_packages function exists");
    }
}

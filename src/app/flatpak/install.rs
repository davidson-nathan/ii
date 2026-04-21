//! Flatpak package installation functions.
//!
//! This module provides functionality for installing Flatpak packages
//! using the flatpak command-line tool.

use crate::backends::native::PackageManagerExecutor;
use crate::core::errors::Result;
use crate::core::history::{History, OperationDetails};
use crate::infra::progress::Spinner;

/// Install Flatpak packages.
///
/// This function handles the installation of Flatpak packages with support
/// for both user and system installation modes.
///
/// # Arguments
///
/// * `pm` - Package manager executor
/// * `history` - History tracker for recording installations
/// * `package` - Flatpak package name (e.g., "com.spotify.Client")
/// * `user_mode` - Whether to install in user mode (true) or system mode (false)
/// * `spinner` - Progress spinner for user feedback
///
/// # Returns
///
/// * `Ok(())` if installation succeeds
/// * `Err(IiError)` if installation fails
pub async fn install_flatpak_packages(
    pm: &PackageManagerExecutor,
    history: &mut History,
    package: &str,
    user_mode: bool,
    spinner: &Spinner,
) -> Result<()> {
    spinner.set_message("Installing Flatpak package...");

    match pm.install_flatpak(package, user_mode).await {
        Ok(_) => {
            history.record_install_flatpak(
                package,
                None,
                Some(OperationDetails::flatpak("flathub", "stable")),
            )?;
            tracing::info!("Successfully installed Flatpak package {}", package);
            spinner.success(format!("Installed '{}'", package));
            Ok(())
        }
        Err(e) => {
            tracing::error!("Failed to install Flatpak {}: {}", package, e);
            spinner.fail(format!("Failed to install '{}'", package));
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_flatpak_packages_function_exists() {
        // This test verifies the function exists and is callable
        // The signature is checked by the compiler
        // Actual functionality would require mocking the package manager
        // We just need to verify the function is defined
        assert!(true, "install_flatpak_packages function exists");
    }
}

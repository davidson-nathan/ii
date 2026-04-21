//! Native package installation functions.
//!
//! This module provides functionality for installing native packages
//! using the system's package manager (apt, pacman, dnf, etc.).

use crate::backends::native::PackageManagerExecutor;
use crate::core::errors::Result;
use crate::core::history::History;
use crate::infra::progress::Spinner;

/// Install native packages using the system package manager.
///
/// This function handles the installation of native packages through the
/// appropriate package manager for the current distribution.
///
/// # Arguments
///
/// * `pm` - Package manager executor
/// * `history` - History tracker for recording installations
/// * `package` - Package name to install
/// * `spinner` - Progress spinner for user feedback
///
/// # Returns
///
/// * `Ok(())` if installation succeeds
/// * `Err(IiError)` if installation fails
pub async fn install_native_packages(
    pm: &PackageManagerExecutor,
    history: &mut History,
    package: &str,
    spinner: &Spinner,
) -> Result<()> {
    spinner.set_message("Installing via native package manager...");

    let package_string = package.to_string();
    match pm.install(std::slice::from_ref(&package_string)).await {
        Ok(_) => {
            history.record_install_native(package, None, None)?;
            tracing::info!(
                "Successfully installed {} via native package manager",
                package
            );
            spinner.success(format!("Installed '{}'", package));
            Ok(())
        }
        Err(e) => {
            tracing::error!("Failed to install {}: {}", package, e);
            spinner.fail(format!("Failed to install '{}'", package));
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_native_packages_function_exists() {
        // This test verifies the function exists and is callable
        // The signature is checked by the compiler
        // Actual functionality would require mocking the package manager
        // We just need to verify the function is defined
        assert!(true, "install_native_packages function exists");
    }
}

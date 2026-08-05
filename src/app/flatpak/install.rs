//! Flatpak package installation functions.
//!
//! This module provides functionality for installing Flatpak packages
//! using the flatpak command-line tool.

use crate::backends::native::PackageManagerExecutor;
use crate::cli::output::Output;
use crate::cli::render::non_native::{
    phase, print_install_operation, print_install_result, InstallOperation, OpPhase,
};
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
    let out = Output::new();
    let mode = if user_mode { "user" } else { "system" };
    print_install_operation(
        &out,
        &InstallOperation::new("flatpak", package)
            .source("flathub")
            .mode(mode),
    );
    phase(&out, OpPhase::Downloading, Some("via flatpak"));
    spinner.set_message("Installing Flatpak package...");

    match pm.install_flatpak(package, user_mode).await {
        Ok(_) => {
            phase(&out, OpPhase::Recording, None);
            history.record_install_flatpak(
                package,
                None,
                Some(OperationDetails::flatpak("flathub", "stable")),
            )?;
            tracing::info!("Successfully installed Flatpak package {}", package);
            spinner.clear();
            print_install_result(&out, package, None, Some("flatpak"));
            Ok(())
        }
        Err(e) => {
            tracing::error!("Failed to install Flatpak {}: {}", package, e);
            spinner.fail(format!("Failed to install '{}'", package));
            out.error(format!("Failed to install '{}': {}", package, e));
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {}

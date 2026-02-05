//! Install command handler

use crate::builder::MakepkgBuilder;
use crate::builder::PkgBuildGenerator;
use crate::commands::cross::cmd_cross_install;
use crate::config::{Config, RepoConfig};
use crate::distro::{Distro, PackageManager};
use crate::error::{IiError, Result};
use crate::history::History;
use crate::install_mode::InstallContext;
use crate::package_manager::PackageManagerExecutor;
use crate::package_type::{InstallMode, PackageType};
use crate::repo::manager::{PackageInfo, RepoManager};

/// Safely check if the current process is running as root (effective user ID 0)
fn is_running_as_root() -> bool {
    crate::security::Security::is_root()
}

/// Install packages with Smart User Mode
pub async fn cmd_install(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    pm: PackageManagerExecutor,
    cli_user: bool,
    cli_system: bool,
) -> Result<()> {
    let _repo_manager = RepoManager::new(config.clone());
    let is_root = is_running_as_root();

    tracing::info!("Installing packages: {:?}", packages);

    // Check if we're on Arch Linux (can build packages)
    let distro = Distro::detect()?;
    let _can_build = matches!(distro, Distro::Arch | Distro::Manjaro | Distro::EndeavourOS);

    let mut failed_packages: Vec<(String, String)> = Vec::new();

    for package in &packages {
        // Detect package type
        let package_type = PackageType::detect(package)?;

        // Determine install mode based on package type and flags
        let context = InstallContext::determine(&package_type, cli_user, cli_system, is_root)?;

        // Show warning if needed
        if let Some(warning) = context.should_warn() {
            eprintln!("WARNING: {}", warning);
            eprintln!("Installing to {} (system-wide)", context.install_path);

            // Prompt user for confirmation
            eprint!("Do you want to continue? [y/N]: ");
            use std::io::{self, Write};
            io::stdout().flush().map_err(|e| IiError::IoError(e))?;

            let mut input = String::new();
            io::stdin()
                .read_line(&mut input)
                .map_err(|e| IiError::IoError(e))?;
            let input = input.trim().to_lowercase();
            if input != "y" && input != "yes" {
                eprintln!("Installation cancelled by user.");
                failed_packages.push((package.clone(), "cancelled".to_string()));
                continue;
            }
        }

        // Show installation info
        println!(
            "Installing {} to {} ({})",
            package,
            context.install_path,
            if context.mode == InstallMode::System {
                "system-wide"
            } else {
                "user-local"
            }
        );

        // Prepare context-aware Package Manager Executor
        // If User mode, we MUST disable sudo to avoid permissions issues (e.g. root-owned ~/.local)
        let ctx_pm = if context.mode == InstallMode::User {
             pm.clone().without_sudo()
        } else {
             // System mode: keep original (likely sudo-enabled) or ensure it
             pm.clone().with_sudo()
        };

        // Perform installation based on package type
        match package_type {
            PackageType::Native => {
                // Native packages always use system-wide installation
                match ctx_pm.install(&[package.clone()]) {
                    Ok(_) => {
                        history.record_install(package)?;
                        tracing::info!(
                            "Successfully installed {} via native package manager",
                            package
                        );
                    }
                    Err(e) => {
                        tracing::error!("Failed to install {}: {}", package, e);
                        failed_packages
                            .push((package.clone(), "native package manager".to_string()));
                    }
                }
            }
            PackageType::Flatpak => {
                // Install Flatpak with user/system mode
                let user_mode = context.mode == InstallMode::User;
                match ctx_pm.install_flatpak(package, user_mode) {
                    Ok(_) => {
                        history.record_install(package)?;
                        tracing::info!("Successfully installed Flatpak package {}", package);
                    }
                    Err(e) => {
                        tracing::error!("Failed to install Flatpak {}: {}", package, e);
                        failed_packages.push((package.clone(), "Flatpak".to_string()));
                    }
                }
            }
            PackageType::AppImage => {
                // Install AppImage to specified path
                match ctx_pm.install_appimage(package, &context.install_path) {
                    Ok(_) => {
                        history.record_install(package)?;
                        tracing::info!("Successfully installed AppImage {}", package);
                    }
                    Err(e) => {
                        tracing::error!("Failed to install AppImage {}: {}", package, e);
                        failed_packages.push((package.clone(), "AppImage".to_string()));
                    }
                }
            }
            PackageType::Tarball => {
                // Tarball installation is a planned feature
                eprintln!("WARNING: Tarball installation is a planned feature that will be implemented in a future release.");
                eprintln!("         This functionality is not yet available.");
                failed_packages.push((package.clone(), "tarball".to_string()));
            }
            PackageType::CrossDistro => {
                // Handle cross-distro installation by delegating to cross module
                // This handles all prefixes (deb:, rpm:, tar:) and searching configured repos
                tracing::info!("Delegating to cross-distro installer for {}", package);
                match cmd_cross_install(config, history, vec![package.clone()]).await {
                    Ok(_) => {
                        // History recording is handled within cmd_cross_install
                    }
                    Err(e) => {
                        tracing::error!(
                            "Failed to install cross-distro package {}: {}",
                            package,
                            e
                        );
                        failed_packages.push((package.clone(), "cross-distro".to_string()));
                    }
                }
            }
            PackageType::Build => {
                // Build from source - not applicable for install command
                tracing::warn!(
                    "Build package type not applicable for install command: {}",
                    package
                );
                failed_packages.push((package.clone(), "build".to_string()));
            }
            PackageType::DebFile => {
                // Install .deb file
                match crate::repo::install_deb_file(config, package).await {
                    Ok(_) => {
                        history.record_install(package)?;
                        tracing::info!("Successfully installed .deb file {}", package);
                    }
                    Err(e) => {
                        tracing::error!(
                            "Failed to install .deb file {}: {}",
                            package,
                            e
                        );
                        failed_packages.push((package.clone(), ".deb file".to_string()));
                    }
                }
            }
            PackageType::RpmFile => {
                // Install .rpm file
                match crate::repo::install_rpm_file(config, package).await {
                    Ok(_) => {
                        history.record_install(package)?;
                        tracing::info!("Successfully installed .rpm file {}", package);
                    }
                    Err(e) => {
                        tracing::error!(
                            "Failed to install .rpm file {}: {}",
                            package,
                            e
                        );
                        failed_packages.push((package.clone(), ".rpm file".to_string()));
                    }
                }
            }
        }
    }

    // Report any failures at end
    if !failed_packages.is_empty() {
        let error_msg = failed_packages
            .iter()
            .map(|(pkg, msg)| format!("{} (failed to install via {})", pkg, msg))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(IiError::PackageNotFoundInRepo(
            failed_packages[0].0.clone(),
            error_msg,
        ));
    }

    Ok(())
}

/// Try to build a foreign package from configured repositories
pub async fn try_build_foreign_package(
    config: &Config,
    repo_manager: &RepoManager,
    package: &str,
) -> Result<bool> {
    tracing::info!(
        "Attempting to build package {} from foreign repositories",
        package
    );

    match repo_manager.find_package(package).await {
        Ok((repo, pkg_info)) => {
            tracing::info!(
                "Found package {} in repo {} (version: {})",
                package,
                repo.name,
                pkg_info.version
            );

            // Download package
            let pkg_path = download_foreign_package(config, &pkg_info).await?;

            // Generate PKGBUILD based on package type
            let pkgbuild_path = generate_pkgbuild(config, &repo, &pkg_info, &pkg_path)?;

            // Build and install using makepkg
            MakepkgBuilder::build_and_install(&pkgbuild_path, true)?;

            Ok(true)
        }
        Err(e) => {
            tracing::warn!(
                "Package {} not found in any configured repository: {}",
                package,
                e
            );
            Ok(false)
        }
    }
}

/// Download a foreign package
pub async fn download_foreign_package(
    config: &Config,
    pkg_info: &PackageInfo,
) -> Result<std::path::PathBuf> {
    let mut downloader = crate::download::Downloader::new();
    let dest = config.cache_dir.join(&pkg_info.filename);

    // Check if file already exists
    if dest.exists() {
        tracing::info!("File found in cache: {}", dest.display());
        
        // If we have a checksum, verify it
        if let Some(expected_sha256) = &pkg_info.sha256 {
            tracing::info!("Verifying cached file...");
            match downloader.verify_sha256(&dest, expected_sha256) {
                Ok(true) => {
                    tracing::info!("Cached file verified successfully");
                    return Ok(dest);
                }
                _ => {
                    tracing::warn!("Cached file verification failed, re-downloading");
                }
            }
        } else {
            // No checksum to verify, assume it's good (user can force refresh if needed)
            tracing::info!("Using cached file (no checksum available)");
            return Ok(dest);
        }
    }

    tracing::info!("Downloading package from {}", pkg_info.url);
    downloader.download(&pkg_info.url, &dest).await?;

    // Verify SHA256 if available
    if let Some(expected_sha256) = &pkg_info.sha256 {
        let valid = downloader.verify_sha256(&dest, expected_sha256)?;
        if !valid {
            return Err(IiError::VerificationFailed(
                "SHA256 mismatch for downloaded package".to_string(),
            ));
        }
    }

    Ok(dest)
}

/// Generate PKGBUILD for foreign package
fn generate_pkgbuild(
    config: &Config,
    repo: &RepoConfig,
    pkg_info: &PackageInfo,
    pkg_path: &std::path::Path,
) -> Result<std::path::PathBuf> {
    let build_dir = config.build_root.join(&pkg_info.name);

    // Double-check pattern to mitigate TOCTOU race conditions
    match std::fs::symlink_metadata(&build_dir) {
        Ok(metadata) => {
            if !metadata.is_dir() || metadata.file_type().is_symlink() {
                return Err(IiError::BuildFailed(
                    "Build directory exists but is not a directory or is a symlink".to_string(),
                ));
            }
            // Directory exists and is safe, proceed
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(&build_dir).map_err(|e| {
                IiError::BuildFailed(format!("Failed to create build directory: {}", e))
            })?;
            // Verify what we created wasn't swapped (double-check)
            let metadata = std::fs::symlink_metadata(&build_dir).map_err(|e| {
                IiError::BuildFailed(format!("Failed to verify build directory: {}", e))
            })?;
            if metadata.file_type().is_symlink() {
                std::fs::remove_dir_all(&build_dir).map_err(|e| {
                    IiError::BuildFailed(format!("Race detected, cleanup failed: {}", e))
                })?;
                return Err(IiError::BuildFailed(
                    "Race condition detected on build directory".to_string(),
                ));
            }
        }
        Err(e) => {
            return Err(IiError::BuildFailed(format!(
                "Failed to stat build directory: {}", e
            )));
        }
    }

    let pkgbuild_content = PkgBuildGenerator::generate_from_foreign(
        &pkg_info.name,
        &pkg_info.version,
        &pkg_info.url,
        pkg_path,
        repo,
        &pkg_info.dependencies,
    )?;

    let pkgbuild_path = build_dir.join("PKGBUILD");
    std::fs::write(&pkgbuild_path, pkgbuild_content)?;

    tracing::info!("Generated PKGBUILD at {}", pkgbuild_path.display());

    Ok(pkgbuild_path)
}

/// Synchronous wrapper for cmd_install
pub fn cmd_install_sync(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    pm: PackageManagerExecutor,
    cli_user: bool,
    cli_system: bool,
) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .map_err(|e| IiError::Unknown(format!("No tokio runtime available: {}", e)))?
        .block_on(cmd_install(config, history, packages, pm, cli_user, cli_system))
}

// use crate::commands::cross::cmd_cross_install; // We will use generic install logic eventually
use crate::config::Config;
use crate::backends::native::detect::Distro;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;
use crate::core::models::install_mode::InstallContext;
use crate::backends::native::PackageManagerExecutor;
use crate::core::models::package::{InstallMode, PackageType};
use crate::backends::cross::manager::RepoManager;

/// Safely check if the current process is running as root
fn is_running_as_root() -> bool {
    crate::security::Security::is_root()
}

/// Install packages workflow
pub async fn install(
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

    let distro = Distro::detect()?;
    let _can_build = matches!(distro, Distro::Arch | Distro::Manjaro | Distro::EndeavourOS);

    let mut failed_packages: Vec<(String, String)> = Vec::new();

    for package in &packages {
        // Detect package type
        let package_type = PackageType::detect(package)?;

        // Determine install mode
        let context = InstallContext::determine(&package_type, cli_user, cli_system, is_root)?;

        // Show warning if needed
        if let Some(warning) = context.should_warn() {
            eprintln!("WARNING: {}", warning);
            eprintln!("Installing to {} (system-wide)", context.install_path);

            // Prompt user for confirmation
            eprint!("Do you want to continue? [y/N]: ");
            use std::io::{self, Write};
            if let Err(e) = io::stdout().flush() {
                 return Err(IiError::IoError(e));
            }

            let mut input = String::new();
            if let Err(e) = io::stdin().read_line(&mut input) {
                 return Err(IiError::IoError(e));
            }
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
        let ctx_pm = pm.clone().without_sudo();

        // Perform installation based on package type
        match package_type {
            PackageType::Native => {
                match ctx_pm.install(&[package.clone()]).await {
                    Ok(_) => {
                        history.record_install(package)?;
                        tracing::info!("Successfully installed {} via native package manager", package);
                    }
                    Err(e) => {
                        tracing::error!("Failed to install {}: {}", package, e);
                        failed_packages.push((package.clone(), "native package manager".to_string()));
                    }
                }
            }
            PackageType::Flatpak => {
                let user_mode = context.mode == InstallMode::User;
                match ctx_pm.install_flatpak(package, user_mode).await {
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
                match ctx_pm.install_appimage(package, &context.install_path).await {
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
                eprintln!("WARNING: Tarball installation is a planned feature.");
                failed_packages.push((package.clone(), "tarball".to_string()));
            }
            PackageType::CrossDistro => {
                // Here we need to call cross installer logic.
                // For now, I'll reference the command directly to avoid circular dependency hell
                // or code duplication before I move cross logic too.
                tracing::info!("Delegating to cross-distro installer for {}", package);
                // We access cmd_cross_install via crate::commands::cross
                match crate::cli::commands::cross::cmd_cross_install(config, history, vec![package.clone()]).await {
                    Ok(_) => {}
                    Err(e) => {
                        tracing::error!("Failed to install cross-distro package {}: {}", package, e);
                        failed_packages.push((package.clone(), "cross-distro".to_string()));
                    }
                }
            }
            PackageType::Build => {
                 tracing::warn!("Build package type not applicable for install command: {}", package);
                 failed_packages.push((package.clone(), "build".to_string()));
            }
            PackageType::DebFile => {
                match crate::backends::cross::install_deb_file(config, package).await {
                    Ok(_) => {
                        history.record_install(package)?;
                        tracing::info!("Successfully installed .deb file {}", package);
                    }
                    Err(e) => {
                        tracing::error!("Failed to install .deb file {}: {}", package, e);
                        failed_packages.push((package.clone(), ".deb file".to_string()));
                    }
                }
            }
            PackageType::RpmFile => {
                 match crate::backends::cross::install_rpm_file(config, package).await {
                    Ok(_) => {
                        history.record_install(package)?;
                        tracing::info!("Successfully installed .rpm file {}", package);
                    }
                    Err(e) => {
                         tracing::error!("Failed to install .rpm file {}: {}", package, e);
                         failed_packages.push((package.clone(), ".rpm file".to_string()));
                    }
                }
            }
        }
    }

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

/// Remove packages workflow
pub async fn remove(
    config: &Config,
    history: &History,
    packages: Vec<String>,
) -> Result<()> {
    let mut pm = PackageManagerExecutor::new(config)?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Removing packages: {:?}", packages);

    for package in &packages {
        match pm.remove(&[package.clone()]).await {
            Ok(_) => {
                history.record_remove(package)?;
                tracing::info!("Successfully removed {}", package);
            }
            Err(e) => {
                tracing::error!("Failed to remove {}: {}", package, e);
                return Err(e);
            }
        }
    }

    Ok(())
}

/// Purge packages workflow
pub async fn purge(
    config: &Config,
    history: &History,
    packages: Vec<String>,
) -> Result<()> {
    let mut pm = PackageManagerExecutor::new(config)?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Purging packages: {:?}", packages);

    for package in &packages {
        match pm.purge(&[package.clone()]).await {
            Ok(_) => {
                history.record_purge(package)?;
                tracing::info!("Successfully purged {}", package);
            }
            Err(e) => {
                tracing::error!("Failed to purge {}: {}", package, e);
                return Err(e);
            }
        }
    }

    Ok(())
}

/// Update all packages workflow
pub async fn update(config: &Config, history: &History) -> Result<()> {
    let mut pm = PackageManagerExecutor::new(config)?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Updating all packages");

    match pm.update().await {
        Ok(_) => {
            tracing::info!("Successfully updated package lists");
        }
        Err(e) => {
            tracing::error!("Failed to update: {}", e);
            return Err(e);
        }
    }

    match pm.upgrade().await {
        Ok(_) => {
            history.record(crate::core::history::Action::Install, "system-upgrade", true, None)?;
            tracing::info!("Successfully upgraded all packages");
        }
        Err(e) => {
            tracing::error!("Failed to upgrade: {}", e);
            return Err(e);
        }
    }

    Ok(())
}

/// Refresh package manager cache workflow
pub async fn refresh(config: &Config) -> Result<()> {
    let is_root = is_running_as_root();

    // Check if running as root and warn user
    if is_root {
        eprintln!("WARNING: The 'refresh' command should NOT be run as root/sudo.");
        eprintln!("Running refresh as root is unnecessary and may cause issues.");
        eprint!("Do you want to continue anyway? [y/N]: ");
        use std::io::{self, Write};
        if let Err(e) = io::stdout().flush() {
            return Err(IiError::IoError(e));
        }

        let mut input = String::new();
        if let Err(e) = io::stdin().read_line(&mut input) {
            return Err(IiError::IoError(e));
        }
        let input = input.trim().to_lowercase();
        if input != "y" && input != "yes" {
            eprintln!("Refresh cancelled by user.");
            return Err(IiError::PrivilegeError(
                "Refresh cancelled: Running as root is not recommended for refresh command".to_string()
            ));
        }
    }

    let mut pm = PackageManagerExecutor::new(config)?
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Refreshing package cache");

    match pm.refresh().await {
        Ok(_) => {
            tracing::info!("Successfully refreshed package cache");
        }
        Err(e) => {
            tracing::error!("Failed to refresh: {}", e);
            return Err(e);
        }
    }

    Ok(())
}

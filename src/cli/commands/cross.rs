//! Cross-distro package management command handler

use crate::app::refresher::CrossRefresher;
use crate::app::updater::CrossUpdater;
use crate::app::AppState;
use crate::cli::CrossAction;
use crate::core::errors::Result;
use crate::core::history::History;

/// Cross-distro package management
pub async fn cmd_cross(
    app_state: &AppState,
    history: &mut History,
    action: CrossAction,
) -> Result<()> {
    let _config = &app_state.config;
    match action {
        CrossAction::List => {
            cmd_cross_list(app_state, history).await?;
        }
        CrossAction::Refresh => {
            cmd_cross_refresh(app_state, history).await?;
        }
        CrossAction::Update { package } => {
            cmd_cross_update(app_state, history, package).await?;
        }
        CrossAction::Search { package } => {
            cmd_cross_search(app_state, &package).await?;
        }
        CrossAction::Install { packages } => {
            cmd_cross_install(app_state, history, packages).await?;
        }
        CrossAction::Remove { packages } => {
            cmd_cross_remove(app_state, history, packages).await?;
        }
    }
    Ok(())
}

/// List installed cross-distro packages
pub async fn cmd_cross_list(app_state: &AppState, history: &History) -> Result<()> {
    tracing::info!("Listing cross-distro packages");

    // Use repository service from AppState for database-backed repository listing
    let repos = app_state.repository_service.list()?;
    let repo_configs = app_state.repository_service.to_repo_configs(&repos)?;

    if repos.is_empty() {
        println!("No repositories configured.");
        println!("Add a repository with: ii repo add <type> <name> <url>");
        return Ok(());
    }

    println!("Cross-Distro Packages");
    println!("=====================");
    println!();

    // Get installed packages
    let installed_packages = history.list_packages()?;

    if installed_packages.is_empty() {
        println!("No cross-distro packages installed.");
        println!();
        println!("Configured repositories:");
        println!();

        for repo in &repo_configs {
            println!(" - {} ({:?})", repo.name, repo.repo_type);
            println!(" URL: {}", repo.url);
        }

        println!();
        println!("Use 'ii cross refresh' to check for available packages.");
        println!("Use 'ii cross update' to install packages from repositories.");
    } else {
        println!("Installed Packages:");
        println!("------------------");
        println!();

        for pkg in &installed_packages {
            let update_status = if pkg.has_update() {
                format!(
                    " (update available: {} -> {})",
                    pkg.version,
                    pkg.latest_available.as_deref().unwrap_or("unknown")
                )
            } else {
                String::new()
            };
            // Get repository name directly from the package (repo_name is the natural identifier)
            let repo_name = &pkg.repo_name;
            println!(
                " {} v{} [{}] from {}{}{}",
                pkg.name, pkg.version, pkg.install_mode, repo_name, pkg.install_date, update_status
            );
        }

        println!();
        println!("Use 'ii cross refresh' to check for updates.");
        println!("Use 'ii cross update <package>' to update a specific package.");
        println!("Use 'ii cross update' to update all packages.");
    }

    Ok(())
}

/// Refresh metadata from all repositories
pub async fn cmd_cross_refresh(app_state: &AppState, history: &History) -> Result<()> {
    tracing::info!("Refreshing cross-distro repository metadata");
    let config = &app_state.config;

    // Use repository service from AppState
    let repos = app_state.repository_service.list()?;

    if repos.is_empty() {
        println!("No repositories configured.");
        return Ok(());
    }

    println!("Refreshing metadata from {} repositories...", repos.len());

    let config_arc = std::sync::Arc::new(config.clone());
    let refresher = CrossRefresher::new(std::sync::Arc::clone(&config_arc))?;
    let result = refresher.refresh_all(history).await?;

    println!();
    for detail in &result.details {
        if let Some(error) = &detail.error {
            println!(" {} ... FAILED: {}", detail.repo_name, error);
        } else if detail.cached {
            println!(
                " {} ... CACHED (version: {})",
                detail.repo_name,
                detail.version.as_deref().unwrap_or("N/A")
            );
        } else {
            println!(
                " {} ... OK (version: {})",
                detail.repo_name,
                detail.version.as_deref().unwrap_or("N/A")
            );
        }
    }

    println!();
    println!(
        "Refreshed: {}, Cached: {}, Errors: {}",
        result.refreshed, result.cached, result.errors
    );

    Ok(())
}

/// Update cross-distro packages
pub async fn cmd_cross_update(
    app_state: &AppState,
    history: &mut History,
    package: Option<String>,
) -> Result<()> {
    match package {
        Some(pkg_name) => {
            tracing::info!("Updating cross-distro package: {}", pkg_name);
            cmd_cross_update_single(app_state, history, &pkg_name).await?;
        }
        None => {
            tracing::info!("Updating all cross-distro packages");
            cmd_cross_update_all(app_state, history).await?;
        }
    }
    Ok(())
}

/// Update a single cross-distro package
pub async fn cmd_cross_update_single(
    app_state: &AppState,
    history: &mut History,
    pkg_name: &str,
) -> Result<()> {
    let config = std::sync::Arc::new(app_state.config.clone());
    let updater = CrossUpdater::new(std::sync::Arc::clone(&config));

    // Check if package is installed
    let installed = history.get_package(pkg_name)?;
    let installed_pkg = match installed {
        Some(pkg) => pkg,
        None => {
            println!(
                "Package '{}' is not installed as a cross-distro package.",
                pkg_name
            );
            println!("Use 'ii install {}' to install it first.", pkg_name);
            return Ok(());
        }
    };

    println!(
        "Checking for updates to '{}' (current: {})...",
        pkg_name, installed_pkg.version
    );

    // Check for updates
    let update_info = match updater.check_update_for_package(history, pkg_name).await? {
        Some(info) => info,
        None => {
            println!(
                "Package '{}' is already up to date ({}).",
                pkg_name, installed_pkg.version
            );
            return Ok(());
        }
    };

    println!(
        "Update available: {} -> {}",
        update_info.current_version, update_info.latest_version
    );

    let result = updater.update_package(history, pkg_name).await?;
    if result.success {
        println!("{}", result.message);
    } else {
        eprintln!("Error: {}", result.message);
    }

    Ok(())
}

/// Update all cross-distro packages with available updates
pub async fn cmd_cross_update_all(app_state: &AppState, history: &mut History) -> Result<()> {
    let config = std::sync::Arc::new(app_state.config.clone());
    let updater = CrossUpdater::new(std::sync::Arc::clone(&config));
    let packages = history.list_packages()?;

    if packages.is_empty() {
        println!("No cross-distro packages installed.");
        return Ok(());
    }

    println!(
        "Checking {} installed cross-distro packages for updates...",
        packages.len()
    );
    println!();

    let updates = updater.check_updates(history).await?;

    if updates.is_empty() {
        println!("All packages are up to date.");
        return Ok(());
    }

    println!("{} update(s) available:", updates.len());
    for update in &updates {
        println!(
            " - {}: {} -> {}",
            update.name, update.current_version, update.latest_version
        );
    }
    println!();

    // Update each package
    let mut success_count = 0;
    let mut error_count = 0;

    for update in updates {
        println!("Updating {} ...", update.name);
        match updater.update_package(history, &update.name).await {
            Ok(result) => {
                if result.success {
                    success_count += 1;
                    println!(" {}", result.message);
                } else {
                    error_count += 1;
                    eprintln!(" Error: {}", result.message);
                }
            }
            Err(e) => {
                error_count += 1;
                eprintln!(" Error: {}", e);
            }
        }
    }

    println!();
    println!(
        "Update complete: {} succeeded, {} failed",
        success_count, error_count
    );

    Ok(())
}

/// Search for a package in configured repositories
pub async fn cmd_cross_search(app_state: &AppState, package: &str) -> Result<()> {
    tracing::info!("Searching for package: {}", package);
    let config = &app_state.config;

    // Use repository service from AppState - get Repository objects directly
    let repos = app_state.repository_service.list()?;

    let config_arc = std::sync::Arc::new(config.clone());
    let repo_manager = crate::backends::cross::RepoManager::new(std::sync::Arc::clone(&config_arc));

    println!(
        "Searching for '{}' in {} configured repositories:",
        package,
        repos.len()
    );
    println!("----------------------------------------------------------------");

    let mut found = false;

    for repo in &repos {
        if !repo.enabled {
            continue;
        }

        match repo_manager.search_repo(repo, package).await {
            Ok(Some(pkg_info)) => {
                println!(
                    "[{}] {} v{} ({})",
                    repo.name, pkg_info.name, pkg_info.version, pkg_info.filename
                );
                println!(" URL: {}", pkg_info.url);
                if let Some(sha) = &pkg_info.sha256 {
                    println!(" SHA256: {}", sha);
                }
                println!();
                found = true;
            }
            Ok(None) => {
                // Not found in this repo, continue
            }
            Err(e) => {
                tracing::warn!("Error searching repo {}: {}", repo.name, e);
            }
        }
    }

    if !found {
        println!(
            "Package '{}' not found in any configured repository.",
            package
        );
        println!("\nTip: Add a repository using 'ii repo add <type> <name> <url>'");
    }

    Ok(())
}

/// Install packages from configured repositories
///
/// Supports package prefixes to filter by repository type:
/// - rpm:package-name - Search only RPM repositories
/// - deb:package-name - Search only DEB repositories
/// - tar:package-name - Search only tarball repositories
/// - package-name - Search all repository types
pub async fn cmd_cross_install(
    app_state: &AppState,
    history: &mut History,
    packages: Vec<String>,
) -> Result<()> {
    let config = &app_state.config;
    crate::app::cross_install::install_cross_packages(
        config,
        history,
        &packages,
        &app_state.repository_service,
    )
    .await
}

/// Remove cross-distro packages
pub async fn cmd_cross_remove(
    _app_state: &AppState,
    history: &mut History,
    packages: Vec<String>,
) -> Result<()> {
    tracing::info!("Removing cross-distro packages: {:?}", packages);

    // Initialize formatter
    let formatter = crate::infra::progress::formatter::TerminalFormatter::with_colors(true);

    // Print initial message
    println!(
        "{}",
        formatter.format_info(&format!(
            "Removing {} cross-distro package(s)",
            packages.len()
        ))
    );

    let mut successfully_removed = 0;
    let mut not_found = Vec::new();

    for package in &packages {
        // Check if package is installed as a cross-distro package
        let installed = history.get_package(package)?;

        match installed {
            Some(_pkg_info) => {
                // Remove the launcher from ~/.local/bin/
                let launcher_path = std::path::PathBuf::from(format!(
                    "{}/.local/bin/{}",
                    std::env::var("HOME").unwrap_or_else(|_| ".".to_string()),
                    package
                ));

                if launcher_path.exists() {
                    std::fs::remove_file(&launcher_path).map_err(|e| {
                        crate::core::errors::IiError::Unknown(format!(
                            "Failed to remove launcher {}: {}",
                            launcher_path.display(),
                            e
                        ))
                    })?;
                    tracing::info!("Removed launcher: {}", launcher_path.display());
                }

                // Remove the installation directory
                let install_dir = std::path::PathBuf::from(format!(
                    "{}/.local/share/ii/apps/{}",
                    std::env::var("HOME").unwrap_or_else(|_| ".".to_string()),
                    package
                ));

                if install_dir.exists() {
                    std::fs::remove_dir_all(&install_dir).map_err(|e| {
                        crate::core::errors::IiError::Unknown(format!(
                            "Failed to remove installation directory {}: {}",
                            install_dir.display(),
                            e
                        ))
                    })?;
                    tracing::info!("Removed installation directory: {}", install_dir.display());
                }

                // Remove the record from the database
                history.remove_package(package)?;
                tracing::info!("Successfully removed cross-distro package: {}", package);
                successfully_removed += 1;
            }
            None => {
                tracing::warn!("Cross-distro package '{}' not found", package);
                not_found.push(package.clone());
            }
        }
    }

    // Print results
    if successfully_removed > 0 {
        println!(
            "{}",
            formatter.format_removed(&format!(
                "Successfully removed {} cross-distro package(s)",
                successfully_removed
            ))
        );
    }

    if !not_found.is_empty() {
        println!();
        println!(
            "{}",
            formatter.format_warning(&format!(
                "The following cross-distro package(s) were not found: {}",
                not_found.join(", ")
            ))
        );
    }

    Ok(())
}

/// Synchronous wrapper for cmd_cross
pub fn cmd_cross_sync(
    app_state: &AppState,
    history: &mut History,
    action: CrossAction,
) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .map_err(|e| {
            crate::core::errors::IiError::Unknown(format!("No tokio runtime available: {}", e))
        })?
        .block_on(cmd_cross(app_state, history, action))
}

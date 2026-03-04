//! Cross-distro package management command handler

use crate::app::refresher::CrossRefresher;
use crate::app::updater::CrossUpdater;
use crate::app::AppState;
use crate::cli::output::Output;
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
        CrossAction::List { slots, package } => {
            cmd_cross_list(app_state, history, slots, package).await?;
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
pub async fn cmd_cross_list(
    app_state: &AppState, 
    history: &History,
    slots: bool,
    package_filter: Option<String>,
) -> Result<()> {
    let out = Output::new();

    // If slots flag is set, show slots instead of regular list
    if slots {
        return cmd_list_slots(app_state, package_filter).await;
    }

    tracing::info!("Listing cross-distro packages");

    let out = Output::new();

    // Use repository service from AppState for database-backed repository listing
    let repos = app_state.repository_service.list()?;
    let repo_configs = app_state.repository_service.to_repo_configs(&repos)?;

    if repos.is_empty() {
        out.print("No repositories configured.");
        out.print("Add a repository with: ii repo add <type> <name> <url>");
        return Ok(());
    }

    out.header("Cross-Distro Packages");
    out.blank();

    // Get installed packages
    let installed_packages = history.list_packages()?;

    if installed_packages.is_empty() {
        out.print("No cross-distro packages installed.");
        out.blank();
        out.subheader("Configured repositories:");
        out.blank();

        for repo in &repo_configs {
            out.print(format!(" - {} ({:?})", repo.name, repo.repo_type));
            out.print(format!(" URL: {}", repo.url));
        }

        out.blank();
        out.print("Use 'ii cross refresh' to check for available packages.");
        out.print("Use 'ii cross update' to install packages from repositories.");
    } else {
        out.subheader("Installed Packages:");
        out.separator();
        out.blank();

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
            out.print(format!(
                " {} v{} [{}] from {}{}{}",
                pkg.name, pkg.version, pkg.install_mode, repo_name, pkg.install_date, update_status
            ));
        }

        out.blank();
        out.print("Use 'ii cross refresh' to check for updates.");
        out.print("Use 'ii cross update <package>' to update a specific package.");
        out.print("Use 'ii cross update' to update all packages.");
    }

    Ok(())
}

/// List slots for packages
pub async fn cmd_list_slots(
    app_state: &AppState,
    package_filter: Option<String>,
) -> Result<()> {
    use crate::app::slots::SlotManager;
    use crate::core::errors::IiError;
    
    let out = Output::new();
    
    // Open a new database connection
    let db = rusqlite::Connection::open(&app_state.config.db_path)
        .map_err(IiError::DatabaseError)?;
    let slot_manager = SlotManager::new(db);
    
    out.header("Package Slots");
    out.blank();
    
    if let Some(ref pkg_name) = package_filter {
        // List slots for specific package
        let slots = slot_manager.get_slots(pkg_name)?;
        if slots.is_empty() {
            out.print(format!("No slots found for package '{}'", pkg_name));
        } else {
            out.subheader(format!("Slots for '{}':", pkg_name));
            out.separator();
            for slot in slots {
                out.print(format!(
                    "  {} [{}] - {}",
                    slot.slot,
                    slot.source.display_name(),
                    slot.binary_path.as_deref().unwrap_or("no binary")
                ));
            }
        }
    } else {
        // List all packages with their slots
        // Re-open connection for this query
        let db2 = rusqlite::Connection::open(&app_state.config.db_path)
            .map_err(IiError::DatabaseError)?;
        let mut stmt = db2.prepare(
            "SELECT DISTINCT name FROM installed_packages ORDER BY name"
        )?;
        
        let package_names: Vec<String> = stmt
            .query_map([], |row| row.get(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        
        if package_names.is_empty() {
            out.print("No packages installed.");
        } else {
            for pkg_name in package_names {
                let slots = slot_manager.get_slots(&pkg_name)?;
                if slots.len() > 1 {
                    out.subheader(format!("{} ({} slots):", pkg_name, slots.len()));
                    for slot in &slots {
                        out.print(format!(
                            "  - {} [{}]",
                            slot.slot,
                            slot.source.display_name()
                        ));
                    }
                } else if let Some(slot) = slots.first() {
                    out.print(format!(
                        "{} [{}]",
                        pkg_name,
                        slot.source.display_name()
                    ));
                }
            }
        }
    }
    
    out.blank();
    Ok(())
}

/// Refresh metadata from all repositories
pub async fn cmd_cross_refresh(app_state: &AppState, history: &History) -> Result<()> {
    tracing::info!("Refreshing cross-distro repository metadata");
    let config = &app_state.config;

    let out = Output::new();

    // Use repository service from AppState
    let repos = app_state.repository_service.list()?;

    if repos.is_empty() {
        out.print("No repositories configured.");
        return Ok(());
    }

    out.print(format!(
        "Refreshing metadata from {} repositories...",
        repos.len()
    ));

    let config_arc = std::sync::Arc::new(config.clone());
    let refresher = CrossRefresher::new(std::sync::Arc::clone(&config_arc))?;
    let result = refresher.refresh_all(history).await?;

    out.blank();
    for detail in &result.details {
        if let Some(error) = &detail.error {
            out.print(format!(" {} ... FAILED: {}", detail.repo_name, error));
        } else if detail.cached {
            out.print(format!(
                " {} ... CACHED (version: {})",
                detail.repo_name,
                detail.version.as_deref().unwrap_or("N/A")
            ));
        } else {
            out.print(format!(
                " {} ... OK (version: {})",
                detail.repo_name,
                detail.version.as_deref().unwrap_or("N/A")
            ));
        }
    }

    out.blank();
    out.print(format!(
        "Refreshed: {}, Cached: {}, Errors: {}",
        result.refreshed, result.cached, result.errors
    ));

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
    let out = Output::new();
    let config = std::sync::Arc::new(app_state.config.clone());
    let updater = CrossUpdater::new(std::sync::Arc::clone(&config));

    // Check if package is installed
    let installed = history.get_package(pkg_name)?;
    let installed_pkg = match installed {
        Some(pkg) => pkg,
        None => {
            out.print(format!(
                "Package '{}' is not installed as a cross-distro package.",
                pkg_name
            ));
            out.print(format!(
                "Use 'ii install {}' to install it first.",
                pkg_name
            ));
            return Ok(());
        }
    };

    out.print(format!(
        "Checking for updates to '{}' (current: {})...",
        pkg_name, installed_pkg.version
    ));

    // Check for updates
    let update_info = match updater.check_update_for_package(history, pkg_name).await? {
        Some(info) => info,
        None => {
            out.print(format!(
                "Package '{}' is already up to date ({}).",
                pkg_name, installed_pkg.version
            ));
            return Ok(());
        }
    };

    out.print(format!(
        "Update available: {} -> {}",
        update_info.current_version, update_info.latest_version
    ));

    let result = updater.update_package(history, pkg_name).await?;
    if result.success {
        out.print(result.message);
    } else {
        out.error(result.message);
    }

    Ok(())
}

/// Update all cross-distro packages with available updates
pub async fn cmd_cross_update_all(app_state: &AppState, history: &mut History) -> Result<()> {
    let out = Output::new();
    let config = std::sync::Arc::new(app_state.config.clone());
    let updater = CrossUpdater::new(std::sync::Arc::clone(&config));
    let packages = history.list_packages()?;

    if packages.is_empty() {
        out.print("No cross-distro packages installed.");
        return Ok(());
    }

    out.print(format!(
        "Checking {} installed cross-distro packages for updates...",
        packages.len()
    ));
    out.blank();

    let updates = updater.check_updates(history).await?;

    if updates.is_empty() {
        out.print("All packages are up to date.");
        return Ok(());
    }

    out.print(format!("{} update(s) available:", updates.len()));
    for update in &updates {
        out.print(format!(
            " - {}: {} -> {}",
            update.name, update.current_version, update.latest_version
        ));
    }
    out.blank();

    // Update each package
    let mut success_count = 0;
    let mut error_count = 0;

    for update in updates {
        out.print(format!("Updating {} ...", update.name));
        match updater.update_package(history, &update.name).await {
            Ok(result) => {
                if result.success {
                    success_count += 1;
                    out.print(format!(" {}", result.message));
                } else {
                    error_count += 1;
                    out.error(format!(" {}", result.message));
                }
            }
            Err(e) => {
                error_count += 1;
                out.error(format!(" {}", e));
            }
        }
    }

    out.blank();
    out.print(format!(
        "Update complete: {} succeeded, {} failed",
        success_count, error_count
    ));

    Ok(())
}

/// Search for a package in configured repositories
pub async fn cmd_cross_search(app_state: &AppState, package: &str) -> Result<()> {
    tracing::info!("Searching for package: {}", package);
    let config = &app_state.config;

    let out = Output::new();

    // Use repository service from AppState - get Repository objects directly
    let repos = app_state.repository_service.list()?;

    let config_arc = std::sync::Arc::new(config.clone());
    let repo_manager = crate::backends::cross::RepoManager::new(std::sync::Arc::clone(&config_arc));

    out.print(format!(
        "Searching for '{}' in {} configured repositories:",
        package,
        repos.len()
    ));
    out.separator();

    let mut found = false;

    for repo in &repos {
        if !repo.enabled {
            continue;
        }

        match repo_manager.search_repo(repo, package).await {
            Ok(Some(pkg_info)) => {
                out.print(format!(
                    "[{}] {} v{} ({})",
                    repo.name, pkg_info.name, pkg_info.version, pkg_info.filename
                ));
                out.print(format!(" URL: {}", pkg_info.url));
                if let Some(sha) = &pkg_info.sha256 {
                    out.print(format!(" SHA256: {}", sha));
                }
                out.blank();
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
        out.print(format!(
            "Package '{}' not found in any configured repository.",
            package
        ));
        out.print("");
        out.print("Tip: Add a repository using 'ii repo add <type> <name> <url>'");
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

    let out = Output::new();

    // Initialize formatter
    let formatter = crate::infra::progress::formatter::TerminalFormatter::with_colors(true);

    // Print initial message
    out.print(formatter.format_info(&format!(
        "Removing {} cross-distro package(s)",
        packages.len()
    )));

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
        out.print(formatter.format_removed(&format!(
            "Successfully removed {} cross-distro package(s)",
            successfully_removed
        )));
    }

    if !not_found.is_empty() {
        out.blank();
        out.print(formatter.format_warning(&format!(
            "The following cross-distro package(s) were not found: {}",
            not_found.join(", ")
        )));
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

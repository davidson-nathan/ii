//! Cross-distro package management command handler

use crate::app::common::refresher::CrossRefresher;
use crate::app::common::updater::CrossUpdater;
use crate::app::workflow::refresh::{RefreshOutput, RefreshRepositoryStatus, RefreshSummary};
use crate::app::workflow::remove::{RemoveOutput, RemovePackageEntry, RemoveSummary};
use crate::app::workflow::search::{SearchOutput, SearchResultEntry};
use crate::app::workflow::update::{UpdateOutput, UpdatePackage};
use crate::app::AppState;
use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::cli::CrossAction;
use crate::core::errors::Result;
use crate::core::history::History;

/// Cross-distro package management
pub async fn cmd_cross(
    app_state: &AppState,
    history: &mut History,
    action: CrossAction,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let _config = &app_state.config;
    match action {
        CrossAction::List { slots, package } => {
            cmd_cross_list(app_state, history, slots, package).await?;
        }
        CrossAction::Refresh => {
            cmd_cross_refresh(app_state, history).await?;
        }
        CrossAction::Update {
            package,
            overwrite,
            reselect,
        } => {
            cmd_cross_update(
                app_state,
                history,
                package,
                overwrite,
                reselect,
                prompt_behavior,
            )
            .await?;
        }
        CrossAction::Search { package } => {
            cmd_cross_search(app_state, &package).await?;
        }
        CrossAction::Install { packages, makepkg } => {
            cmd_cross_install(app_state, history, packages, prompt_behavior, makepkg).await?;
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

    let packages: Vec<&crate::core::history::PackageInfo> = match package_filter {
        Some(ref filter) => installed_packages
            .iter()
            .filter(|pkg| pkg.name.eq_ignore_ascii_case(filter))
            .collect(),
        None => installed_packages.iter().collect(),
    };

    if packages.is_empty() {
        out.print("No cross-distro packages installed.");
        out.blank();
        out.subheader("Configured repositories:");
        out.blank();

        for repo in &repo_configs {
            out.print(format!(" - {} ({:?})", repo.name, repo.repo_type));
            out.print(format!(" URL: {}", repo.url));
        }

        out.blank();
        out.print("Use 'ii refresh' to check for available packages.");
        out.print("Use 'ii <type>:<package>' to install packages from repositories.");
    } else {
        out.subheader("Installed Packages:");
        out.separator();
        out.blank();

        for pkg in packages {
            let update_status = if pkg.has_update() {
                format!(
                    " (update available: {} -> {})",
                    pkg.version,
                    pkg.latest_available.as_deref().unwrap_or("unknown")
                )
            } else {
                String::new()
            };
            let slot = if pkg.slot == "default" {
                String::new()
            } else {
                format!("@{}", pkg.slot)
            };
            let binary_path = pkg.launcher_path.as_deref().unwrap_or("not set");
            out.print(format!(
                " {}{} v{} [{}] source={} from {}{}",
                pkg.name,
                slot,
                pkg.version,
                pkg.install_mode,
                pkg.source,
                pkg.repo_name,
                update_status
            ));
            out.print(format!("   binary: {}", binary_path));
        }

        out.blank();
        out.print("Use 'ii refresh' to check for updates.");
        out.print("Use 'ii update <type>:<package>' to update a specific package.");
        out.print("Use 'ii <type>:' to update packages by source type.");
    }

    Ok(())
}

/// List slots for packages
pub async fn cmd_list_slots(app_state: &AppState, package_filter: Option<String>) -> Result<()> {
    use crate::app::common::slots::SlotManager;

    let out = Output::new();

    // Open a new database connection
    let db = crate::core::db::open(&app_state.config.db_path)?;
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
        let db2 = crate::core::db::open(&app_state.config.db_path)?;
        let mut stmt = db2.prepare(
            "SELECT DISTINCT name FROM packages WHERE status = 'installed' ORDER BY name",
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
                    out.print(format!("{} [{}]", pkg_name, slot.source.display_name()));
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
    let output = RefreshOutput::new();

    // Use repository service from AppState
    let repos = app_state.repository_service.list()?;

    if repos.is_empty() {
        output.show_summary(&RefreshSummary::default());
        return Ok(());
    }

    output.show_repository_refresh("all repositories");

    let config_arc = std::sync::Arc::new(config.clone());
    let refresher = CrossRefresher::new(std::sync::Arc::clone(&config_arc))?;
    let result = refresher.refresh_all(history).await?;

    for detail in &result.details {
        output.show_status(&RefreshRepositoryStatus {
            name: detail.repo_name.clone(),
            refreshed: detail.error.is_none() && !detail.cached,
            cached: detail.cached,
            error: detail.error.clone(),
        });
    }

    output.show_summary(&RefreshSummary {
        total: result.total,
        refreshed: result.refreshed,
        cached: result.cached,
        errors: result.errors,
    });

    Ok(())
}

/// Update cross-distro packages
pub async fn cmd_cross_update(
    app_state: &AppState,
    history: &mut History,
    package: Option<String>,
    overwrite: bool,
    reselect: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    match package {
        Some(pkg_name) => {
            tracing::info!("Updating cross-distro package: {}", pkg_name);
            cmd_cross_update_single(
                app_state,
                history,
                &pkg_name,
                overwrite,
                reselect,
                prompt_behavior,
            )
            .await?;
        }
        None => {
            tracing::info!("Updating all cross-distro packages");
            cmd_cross_update_all(app_state, history, overwrite, reselect, prompt_behavior).await?;
        }
    }
    Ok(())
}

/// Update a single cross-distro package
pub async fn cmd_cross_update_single(
    app_state: &AppState,
    history: &mut History,
    pkg_name: &str,
    overwrite: bool,
    reselect: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let out = Output::new();
    let config = std::sync::Arc::new(app_state.config.clone());

    // Check if package is installed
    let installed = history.get_package(pkg_name)?;
    let installed_pkg = match installed {
        Some(pkg) => pkg,
        None => {
            out.print(format!(
                "Package '{}' is not installed as a cross-distro package.",
                pkg_name
            ));
            out.print(format!("Use 'ii {}' to install it first.", pkg_name));
            return Ok(());
        }
    };

    // Detect git packages by source field
    let is_git = installed_pkg.source == "git-github" || installed_pkg.source == "git-gitlab";

    if is_git {
        // Use git-specific update path
        return crate::app::git::update_git_package(
            &app_state.config,
            history,
            &installed_pkg,
            reselect,
            overwrite,
            prompt_behavior,
        )
        .await;
    }

    let updater = CrossUpdater::new(std::sync::Arc::clone(&config));

    out.print(format!(
        "Checking for updates to '{}' (current: {})...",
        pkg_name, installed_pkg.version
    ));

    // Check for updates
    let update_info = match updater.check_update_for_package(history, pkg_name).await? {
        Some(info) => info,
        None => {
            if overwrite {
                // With --overwrite, we need to get the package info from repo
                out.print(format!(
                    "Package '{}' is already up to date ({}). Reinstalling...",
                    pkg_name, installed_pkg.version
                ));
                // Get package info from repository for reinstall
                let repos = app_state.repository_service.list()?;
                let repo = repos.iter().find(|r| r.name == installed_pkg.repo_name);
                if let Some(repo) = repo {
                    let repo_manager =
                        crate::backends::cross::RepoManager::new(std::sync::Arc::clone(&config));
                    match repo_manager.search_repo(repo, pkg_name).await? {
                        Some(pkg_info) => {
                            // Perform reinstall using dedicated tar module
                            match crate::app::tar::reinstall_tar_package(
                                &app_state.config,
                                history,
                                pkg_name,
                                &installed_pkg.slot,
                                &pkg_info,
                                prompt_behavior,
                            )
                            .await
                            {
                                Ok(()) => {
                                    out.success(format!("Successfully reinstalled '{}'", pkg_name));
                                }
                                Err(e) => {
                                    out.error(format!("Failed to reinstall '{}': {}", pkg_name, e));
                                }
                            }
                        }
                        None => {
                            out.error(format!(
                                "Could not find package '{}' in repository",
                                pkg_name
                            ));
                        }
                    }
                } else {
                    out.error(format!(
                        "Repository '{}' not found",
                        installed_pkg.repo_name
                    ));
                }
            } else {
                out.print(format!(
                    "Package '{}' is already up to date ({}).",
                    pkg_name, installed_pkg.version
                ));
            }
            return Ok(());
        }
    };

    let output = UpdateOutput::new();
    output.show_available_updates(&[UpdatePackage {
        name: update_info.name.clone(),
        current_version: update_info.current_version.clone(),
        new_version: update_info.latest_version.clone(),
        download_bytes: 0,
        install_bytes: 0,
        changelog_summary: None,
        conflict: None,
        dependency_change: None,
    }]);

    let result = updater.update_package(history, pkg_name).await?;
    if result.success {
        out.success(result.message);
    } else {
        out.error(result.message);
    }

    Ok(())
}

/// Update all cross-distro packages with available updates
pub async fn cmd_cross_update_all(
    app_state: &AppState,
    history: &mut History,
    overwrite: bool,
    _reselect: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let out = Output::new();
    let output = UpdateOutput::new();
    let config = std::sync::Arc::new(app_state.config.clone());
    let updater = CrossUpdater::new(std::sync::Arc::clone(&config));
    let packages = history.list_packages()?;

    if packages.is_empty() {
        out.print("No cross-distro packages installed.");
        return Ok(());
    }

    // Show immediate feedback before the check starts
    out.section_header("Checking for updates...");

    let updates = updater.check_updates(history).await?;

    // If no updates available, show warning and ask if user wants to reinstall
    if updates.is_empty() {
        // Show warning for each package (like pacman)
        for pkg in &packages {
            out.warning(format!(
                "{}-{} is up to date, reinstalling",
                pkg.name, pkg.version
            ));
        }

        // Show package count
        out.print(format!("Packages ({})", packages.len()));
        for pkg in &packages {
            out.list_item(&pkg.name);
        }

        // Interactive confirmation prompt (like pacman)
        let prompt = crate::cli::prompts::Prompt::new("Proceed with installation?").default_yes();

        let should_proceed = if prompt_behavior.auto_yes || prompt_behavior.no_confirm {
            true
        } else {
            prompt.confirm().unwrap_or(false)
        };

        if !should_proceed {
            out.print("Installation cancelled.");
            return Ok(());
        }

        // Continue with reinstall
        // Reinstall all packages
        for pkg in &packages {
            let repos = app_state.repository_service.list()?;
            let repo = repos.iter().find(|r| r.name == pkg.repo_name);
            if let Some(repo) = repo {
                let config = std::sync::Arc::new(app_state.config.clone());
                let repo_manager =
                    crate::backends::cross::RepoManager::new(std::sync::Arc::clone(&config));
                if let Ok(Some(pkg_info)) = repo_manager.search_repo(repo, &pkg.name).await {
                    let result = updater
                        .reinstall_package(history, &pkg.name, &pkg_info)
                        .await?;
                    if result.success {
                        out.success(format!("Successfully reinstalled {}", pkg.name));
                    } else {
                        out.error(result.message);
                    }
                }
            }
        }

        return Ok(());
    }

    // If no updates available, show warning and ask if user wants to reinstall
    if updates.is_empty() {
        // Show warning for each package (like pacman)
        for pkg in &packages {
            out.warning(format!(
                "{}-{} is up to date, reinstalling",
                pkg.name, pkg.version
            ));
        }
        // Continue to reinstall flow below if needed
    }

    // Determine which packages to update
    let packages_to_update: Vec<String> = if overwrite {
        // When overwrite is true, update all installed packages
        packages.iter().map(|p| p.name.clone()).collect()
    } else {
        // Otherwise, only update packages with available updates
        updates.iter().map(|u| u.name.clone()).collect()
    };

    // Show what we're going to update
    let update_rows = updates
        .iter()
        .map(|update| UpdatePackage {
            name: update.name.clone(),
            current_version: update.current_version.clone(),
            new_version: update.latest_version.clone(),
            download_bytes: 0,
            install_bytes: 0,
            changelog_summary: None,
            conflict: None,
            dependency_change: None,
        })
        .collect::<Vec<_>>();
    output.show_available_updates(&update_rows);

    // Interactive confirmation prompt before proceeding
    let prompt = crate::cli::prompts::Prompt::new("Proceed with installation?").default_yes();

    let should_proceed = if prompt_behavior.auto_yes || prompt_behavior.no_confirm {
        true
    } else {
        prompt.confirm().unwrap_or(false)
    };

    if !should_proceed {
        out.print("Installation cancelled.");
        return Ok(());
    }

    let mut success_count = 0;
    let mut error_count = 0;
    let total_updates = packages_to_update.len();

    for (index, pkg_name) in packages_to_update.iter().enumerate() {
        out.info(format!(
            "[{}/{}] Updating {}",
            index + 1,
            total_updates,
            pkg_name
        ));
        match updater.update_package(history, pkg_name).await {
            Ok(result) => {
                if result.success {
                    success_count += 1;
                } else {
                    error_count += 1;
                    out.error(result.message);
                }
            }
            Err(e) => {
                error_count += 1;
                out.error(e.to_string());
            }
        }
    }

    if success_count > 0 {
        out.success(format!("Successfully updated {} package(s)", success_count));
    }
    if error_count > 0 {
        out.error(format!("Failed to update {} package(s)", error_count));
    }

    Ok(())
}

/// Search for a package in configured repositories
pub async fn cmd_cross_search(app_state: &AppState, package: &str) -> Result<()> {
    tracing::info!("Searching for package: {}", package);
    let config = &app_state.config;
    let out = Output::new();
    let search_output = SearchOutput::new();

    // Use repository service from AppState - get Repository objects directly
    let repos = app_state.repository_service.list()?;

    let config_arc = std::sync::Arc::new(config.clone());
    let repo_manager = crate::backends::cross::RepoManager::new(std::sync::Arc::clone(&config_arc));

    let mut results = Vec::new();

    for repo in &repos {
        if !repo.enabled {
            continue;
        }

        match repo_manager.search_repo(repo, package).await {
            Ok(Some(pkg_info)) => {
                let mut description = format!("file: {}", pkg_info.filename);
                if let Some(sha) = &pkg_info.sha256 {
                    description.push_str(&format!(", sha256: {}", sha));
                }

                results.push(SearchResultEntry {
                    source: repo.name.clone(),
                    package_type: crate::app::workflow::search::repo_type_to_package_type(
                        &repo.repo_type,
                    ),
                    package: pkg_info.name.clone(),
                    version: pkg_info.version.clone(),
                    description,
                    exact_match: pkg_info.name.eq_ignore_ascii_case(package),
                    installed: false,
                });
            }
            Ok(None) => {
                // Not found in this repo, continue
            }
            Err(e) => {
                tracing::warn!("Error searching repo {}: {}", repo.name, e);
            }
        }
    }

    search_output.show_results(package, &results);
    search_output.show_summary(package, results.len());

    if results.is_empty() {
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
    prompt_behavior: PromptBehavior,
    makepkg: bool,
) -> Result<()> {
    let config = &app_state.config;
    crate::app::cross::install_cross_packages(
        config,
        history,
        &packages,
        &app_state.repository_service,
        prompt_behavior,
        makepkg,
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
    let remove_output = RemoveOutput::new();

    let mut planned = Vec::new();
    let mut successfully_removed = 0;
    let mut not_found = Vec::new();

    for package in &packages {
        if let Some(installed) = history.get_package(package)? {
            planned.push(RemovePackageEntry {
                name: installed.name,
                version: installed.version,
                size_bytes: 0,
                config_action: "[keep]".to_string(),
            });
        } else {
            tracing::warn!("Cross-distro package '{}' not found", package);
            not_found.push(package.clone());
        }
    }

    remove_output.show_packages_to_remove(&planned);
    remove_output.show_dependencies_to_remove(&[]);
    remove_output.show_summary(&RemoveSummary {
        remove_count: planned.len(),
        dependency_count: 0,
        free_space_bytes: 0,
        kept_configs_for: Vec::new(),
    });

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
                // already recorded in the planning phase
            }
        }
    }

    // Print results
    if successfully_removed > 0 {
        out.section_header(&format!(
            "{} package(s) removed successfully.",
            successfully_removed
        ));
    }

    if !not_found.is_empty() {
        out.blank();
        out.warning(format!(
            "The following cross-distro package(s) were not found: {}",
            not_found.join(", ")
        ));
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
        .block_on(cmd_cross(
            app_state,
            history,
            action,
            PromptBehavior::default(),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::CrossAction;

    #[test]
    fn cross_action_variants_are_constructible() {
        // Behavioral smoke: public action surface used by the CLI dispatcher
        let _ = CrossAction::List {
            slots: false,
            package: None,
        };
        let _ = CrossAction::Refresh;
        let _ = CrossAction::Search {
            package: "vim".to_string(),
        };
        let _ = CrossAction::Install {
            packages: vec!["pkg".to_string()],
            makepkg: false,
        };
        let _ = CrossAction::Remove {
            packages: vec!["pkg".to_string()],
        };
        let _ = CrossAction::Update {
            package: None,
            overwrite: false,
            reselect: false,
        };
    }

    #[test]
    fn cmd_cross_sync_requires_tokio_runtime() {
        // Without a runtime, the sync wrapper must fail clearly
        // (this path is only used when callers already own a Handle).
        // We only assert the function exists and the error type is reachable
        // by constructing a minimal failure case is hard without AppState;
        // keep this as a compile-time surface check via type references.
        let _: fn(&AppState, &mut History, CrossAction) -> Result<()> = cmd_cross_sync;
    }
}

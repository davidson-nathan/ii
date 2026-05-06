//! Remove workflow orchestration and output formatting.

use crate::app::common::slots::SlotManager;
use crate::backends::native::PackageManagerExecutor;
use crate::cli::output::{CellColor, Column, Output, Row, Table};
use crate::cli::prompts::{self, Prompt, PromptBehavior};
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;
use crate::core::source::PackageSource;
use crate::infra::progress::formatter::format_size;
use std::fs;
use std::path::PathBuf;

use super::{is_running_as_root, parse_cross_package_prefix};

// ---- Output formatting types ----

#[derive(Debug, Clone, Default)]
pub struct RemovePackageEntry {
    pub name: String,
    pub version: String,
    pub size_bytes: u64,
    pub config_action: String,
}

#[derive(Debug, Clone, Default)]
pub struct RemoveSummary {
    pub remove_count: usize,
    pub dependency_count: usize,
    pub free_space_bytes: u64,
    pub kept_configs_for: Vec<String>,
}

pub struct RemoveOutput {
    output: Output,
}

impl RemoveOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    pub fn show_packages_to_remove(&self, packages: &[RemovePackageEntry]) {
        self.output.section_header("Removing packages...");
        self.output.separator_with('=', 80);
        self.output.print("Packages to Remove");
        self.output.separator_with('=', 80);

        if packages.is_empty() {
            self.output.print("No packages selected for removal.");
            return;
        }

        let mut table = Table::new()
            .column(Column::new("Package", 22).color(CellColor::Cyan))
            .column(Column::new("Version", 16))
            .column(Column::new("Size", 12).color(CellColor::Yellow))
            .column(Column::new("Config", 12));

        for package in packages {
            table = table.add_row(
                Row::new()
                    .cell(package.name.as_str())
                    .cell(package.version.as_str())
                    .cell(format_size(package.size_bytes))
                    .cell(package.config_action.as_str()),
            );
        }

        self.output.table(&table);
    }

    pub fn show_dependencies_to_remove(&self, dependencies: &[RemovePackageEntry]) {
        self.output.separator_with('=', 80);
        self.output.print("Dependencies to Remove");
        self.output.separator_with('=', 80);

        if dependencies.is_empty() {
            self.output.print("No dependent packages will be removed.");
            return;
        }

        let mut table = Table::new()
            .column(Column::new("Package", 22).color(CellColor::Cyan))
            .column(Column::new("Version", 16))
            .column(Column::new("Size", 12).color(CellColor::Yellow));

        for dep in dependencies {
            table = table.add_row(
                Row::new()
                    .cell(dep.name.as_str())
                    .cell(dep.version.as_str())
                    .cell(format_size(dep.size_bytes)),
            );
        }

        self.output.table(&table);
    }

    pub fn show_summary(&self, summary: &RemoveSummary) {
        self.output.separator_with('=', 80);
        self.output.print("Summary");
        self.output.separator_with('=', 80);

        self.output.print(format!(
            "Remove:           {} package(s)",
            summary.remove_count
        ));
        self.output.print(format!(
            "Dependencies:     {} package(s)",
            summary.dependency_count
        ));
        self.output.print(format!(
            "Free space:       {}",
            format_size(summary.free_space_bytes)
        ));

        if !summary.kept_configs_for.is_empty() {
            self.output.print(format!(
                "Configuration files kept for: {}",
                summary.kept_configs_for.join(", ")
            ));
        }
    }
}

impl Default for RemoveOutput {
    fn default() -> Self {
        Self::new()
    }
}

// ---- Workflow ----

/// Parse package name and optional slot from input
/// Supports: "package" -> (package, None), "package@slot" -> (package, Some(slot))
fn parse_package_and_slot(input: &str) -> (String, Option<String>) {
    if let Some((name, slot)) = input.split_once('@') {
        (name.to_string(), Some(slot.to_string()))
    } else {
        (input.to_string(), None)
    }
}

fn remove_self_package(
    history: &mut History,
    package_name: &str,
    slot: Option<&str>,
) -> Result<()> {
    use crate::core::dal::{PackageBinaryRepository, PackageRepository};

    let slot_name = slot.unwrap_or("default");

    // Find the package using the new schema
    let pkg_repo = PackageRepository::new(&history.db);
    let package = pkg_repo.get_by_identity(package_name, "git", "github", slot_name)?;

    let package_id = match package {
        Some(pkg) => pkg.id,
        None => {
            return Err(IiError::PackageNotInstalled(format!(
                "{}@{}",
                package_name, slot_name
            )))
        }
    };

    // Remove binaries
    let binary_repo = PackageBinaryRepository::new(&history.db);
    let binaries = binary_repo.list_by_package_id(package_id)?;

    for binary in binaries {
        let binary_path = PathBuf::from(&binary.symlink_path);
        if binary_path.exists() && binary_path.is_file() {
            fs::remove_file(&binary_path).map_err(IiError::IoError)?;
        }
    }

    history.record_remove_for_installed(package_name, Some(slot_name))?;

    // Delete binaries and package (cascade will handle details)
    binary_repo.delete_by_package_id(package_id)?;
    pkg_repo.delete(package_id)?;

    Ok(())
}

/// Remove packages workflow
pub async fn remove(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    all_slots: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    tracing::info!("Removing packages: {:?}", packages);

    let out = Output::new();
    let is_root = is_running_as_root();

    // Partition: native packages are batched into a single PM command;
    // everything else is processed individually by ii.
    let mut native_packages: Vec<String> = Vec::new();
    let mut non_native_packages: Vec<String> = Vec::new();

    let mut i = 0;
    while i < packages.len() {
        let package = &packages[i];
        let (prefix, rest) = parse_cross_package_prefix(package);

        // Handle "url:" followed by another argument (shell splits "url: linux-x64" into two args)
        if prefix == Some("url") && rest.is_empty() {
            // url: is followed by another argument - combine them
            if i + 1 < packages.len() {
                let combined = format!("url:{}", packages[i + 1]);
                non_native_packages.push(combined);
                i += 2;
                continue;
            }
            // No following argument - treat as empty URL (will fail later)
            non_native_packages.push(package.clone());
            i += 1;
            continue;
        }

        if prefix.is_some() {
            non_native_packages.push(package.clone());
            i += 1;
            continue;
        }

        // Normal case: no prefix - check DB for source type
        // Check if this package is installed in the database with a non-native source.
        // This handles the case where PackageType::detect says "Native" but the
        // package was actually installed via url:, git:, tar:, etc.
        let (pkg_name, _pkg_slot) = parse_package_and_slot(package);

        use crate::core::dal::PackageRepository;
        let installed_source = PackageRepository::new(&history.db)
            .list_packages(None, None, Some(pkg_name.as_str()), None)
            .ok()
            .and_then(|pkgs| pkgs.into_iter().next())
            .map(|pkg| pkg.source_type);

        if let Some(ref source) = installed_source {
            let source_str = source.to_string().to_lowercase();
            let non_native_sources: &[&str] = &[
                "git",
                "git-github",
                "git-gitlab",
                "github",
                "gitlab",
                "appimage",
                "tar",
                "tarball",
                "cross-tar",
                "cross-deb",
                "cross-rpm",
                "flatpak",
                "url",
            ];
            if non_native_sources.iter().any(|s| source_str.contains(*s)) {
                non_native_packages.push(package.to_string());
                continue;
            }
        }

        match crate::core::models::package::PackageType::detect(package) {
            Ok(crate::core::models::package::PackageType::Native) => {
                native_packages.push(package.clone());
            }
            _ => non_native_packages.push(package.to_string()),
        }
    }

    let has_non_native = !non_native_packages.is_empty();

    tracing::info!("Removing {} package(s)", packages.len());
    if has_non_native {
        out.section_header(&format!("Removing {} package(s)", packages.len()));
    }

    // ii confirmation is only needed for non-native packages.
    // For native-only removals the native PM handles its own prompts.
    if has_non_native {
        if !prompts::confirm_remove(
            &packages,
            prompt_behavior.auto_yes,
            prompt_behavior.no_confirm,
        )? {
            tracing::warn!("Removal cancelled by user.");
            out.warning("Removal cancelled by user.");
            return Ok(());
        }
    }

    let mut successfully_removed = 0;
    let mut failed_packages: Vec<(String, String)> = Vec::new();

    // Batch-remove all native packages in a single PM command.
    if !native_packages.is_empty() {
        if !is_root {
            out.error(format!(
                "Cannot remove {} — native packages require root privileges.",
                native_packages.join(", ")
            ));
            out.info("Run with sudo:  sudo ii --remove <packages...>");
            return Ok(());
        }

        let mut pm =
            PackageManagerExecutor::new(config)?.with_animation(config.loading_animation());
        if config.dry_run() {
            pm = pm.with_dry_run();
        }

        match pm.remove(&native_packages).await {
            Ok(_) => {
                for pkg in &native_packages {
                    if let Err(e) = history.record_remove_for_installed(pkg, None) {
                        tracing::error!("Failed to record removal of {}: {}", pkg, e);
                    }
                }
                tracing::info!("Removed {} native package(s)", native_packages.len());
                successfully_removed += native_packages.len();
            }
            Err(_) => {
                // The native PM already displayed its error output.
                // Nothing more to add — return immediately.
                return Ok(());
            }
        }
    }

    // Process non-native packages individually through ii's slot-aware dispatch.
    for package in &non_native_packages {
        // Check for cross package prefixes (tar:, deb:, rpm:)
        let (prefix, _package_name) = parse_cross_package_prefix(package);

        if let Some(pkg_type) = prefix {
            // Direct cross package removal - bypass the install system
            match crate::app::cross::remove_cross_package_direct(config, history, package, pkg_type)
                .await
            {
                Ok(_) => {
                    tracing::info!("Successfully removed cross package: {}", package);
                    successfully_removed += 1;
                    continue;
                }
                Err(e) => {
                    // Don't log error for user interrupts (Ctrl+C)
                    if !matches!(e, IiError::AbortedByUser) {
                        tracing::debug!("Failed to remove cross package {}: {}", package, e);
                    }
                    failed_packages
                        .push(((*package).clone(), format!("cross package ({})", pkg_type)));
                    continue;
                }
            }
        }

        // Parse package and slot from input (e.g., firefox@nightly)
        let (package_name, slot) = parse_package_and_slot(package);

        if package_name == "ii" {
            let reinstall_cmd =
                "curl -fsSL https://raw.githubusercontent.com/nathansandev/ii/main/install.sh | sh";
            out.warning("WARNING: This will remove ii itself.");
            out.warning("After removal, you will not have the ii package manager available.");
            out.warning(format!("Reinstall with: {}", reinstall_cmd));
            let confirmed = Prompt::new("Continue removing ii?")
                .default_no()
                .ask(prompt_behavior.auto_yes, prompt_behavior.no_confirm)?;
            if !confirmed {
                out.warning("Skipping ii removal.");
                continue;
            }

            remove_self_package(history, &package_name, slot.as_deref())?;
            successfully_removed += 1;
            out.success("Removed ii");
            continue;
        }

        // Handle slot-specific removal or --all-slots
        let db_conn =
            rusqlite::Connection::open(&config.db_path).map_err(IiError::DatabaseError)?;
        let slot_manager = SlotManager::new(db_conn);

        if all_slots {
            // Remove all slots for this package
            let slots = slot_manager.get_slots(&package_name)?;
            if slots.is_empty() {
                tracing::warn!("Package {} is not installed", package_name);
                continue;
            }

            for slot_info in slots {
                if matches!(
                    slot_info.source,
                    PackageSource::GitHub | PackageSource::GitLab
                ) {
                    match crate::app::git::remove_git_package(
                        history,
                        &package_name,
                        Some(&slot_info.slot),
                    ) {
                        Ok(_) => {
                            tracing::info!(
                                "Successfully removed {} (slot: {})",
                                package_name,
                                slot_info.slot
                            );
                            successfully_removed += 1;
                        }
                        Err(e) => {
                            tracing::error!(
                                "Failed to remove {} (slot: {}): {}",
                                package_name,
                                slot_info.slot,
                                e
                            );
                            failed_packages
                                .push((package_name.clone(), "slot removal failed".to_string()));
                        }
                    }
                    continue;
                }
                if slot_info.source == PackageSource::AppImage {
                    match crate::app::appimage::AppImageHandler::remove_installed_slot(
                        history,
                        &package_name,
                        Some(&slot_info.slot),
                    ) {
                        Ok(_) => {
                            tracing::info!(
                                "Successfully removed {} (slot: {})",
                                package_name,
                                slot_info.slot
                            );
                            successfully_removed += 1;
                        }
                        Err(e) => {
                            tracing::error!(
                                "Failed to remove {} (slot: {}): {}",
                                package_name,
                                slot_info.slot,
                                e
                            );
                            failed_packages
                                .push((package_name.clone(), "slot removal failed".to_string()));
                        }
                    }
                    continue;
                }
                if slot_info.source == PackageSource::Url {
                    match remove_url_package(history, &package_name, &slot_info.slot, is_root) {
                        Ok(_) => {
                            tracing::info!(
                                "Successfully removed {} (slot: {})",
                                package_name,
                                slot_info.slot
                            );
                            successfully_removed += 1;
                        }
                        Err(e) => {
                            tracing::error!(
                                "Failed to remove {} (slot: {}): {}",
                                package_name,
                                slot_info.slot,
                                e
                            );
                            failed_packages
                                .push((package_name.clone(), "slot removal failed".to_string()));
                        }
                    }
                    continue;
                }

                // Use the package manager to remove each slot
                if !is_root {
                    out.error(format!(
                        "Cannot remove '{}' - native packages require root privileges.",
                        package_name
                    ));
                    out.info("Run with sudo:  sudo ii --remove <package>");
                    failed_packages.push((
                        package_name.clone(),
                        "requires root (run with sudo)".to_string(),
                    ));
                    continue;
                }

                let mut pm =
                    PackageManagerExecutor::new(config)?.with_animation(config.loading_animation());
                if config.dry_run() {
                    pm = pm.with_dry_run();
                }

                match pm.remove(&[package_name.to_string()]).await {
                    Ok(_) => {
                        history
                            .record_remove_for_installed(&package_name, Some(&slot_info.slot))?;
                        tracing::info!(
                            "Successfully removed {} (slot: {})",
                            package_name,
                            slot_info.slot
                        );
                        successfully_removed += 1;
                    }
                    Err(e) => {
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!(
                                "Failed to remove {} (slot: {}): {}",
                                package_name,
                                slot_info.slot,
                                e
                            );
                        }
                        failed_packages
                            .push((package_name.clone(), "slot removal failed".to_string()));
                    }
                }
            }
        } else if let Some(slot_name) = slot {
            // Remove specific slot
            if let Some(slot_info) = slot_manager.get_slot(&package_name, &slot_name)? {
                if matches!(
                    slot_info.source,
                    PackageSource::GitHub | PackageSource::GitLab
                ) {
                    match crate::app::git::remove_git_package(
                        history,
                        &package_name,
                        Some(&slot_name),
                    ) {
                        Ok(_) => {
                            tracing::info!(
                                "Successfully removed {} (slot: {})",
                                package_name,
                                slot_name
                            );
                            successfully_removed += 1;
                        }
                        Err(e) => {
                            tracing::error!(
                                "Failed to remove {} (slot: {}): {}",
                                package_name,
                                slot_name,
                                e
                            );
                            failed_packages
                                .push((package_name.clone(), "slot removal failed".to_string()));
                        }
                    }
                    continue;
                }
                if slot_info.source == PackageSource::AppImage {
                    match crate::app::appimage::AppImageHandler::remove_installed_slot(
                        history,
                        &package_name,
                        Some(&slot_name),
                    ) {
                        Ok(_) => {
                            tracing::info!(
                                "Successfully removed {} (slot: {})",
                                package_name,
                                slot_name
                            );
                            successfully_removed += 1;
                        }
                        Err(e) => {
                            tracing::error!(
                                "Failed to remove {} (slot: {}): {}",
                                package_name,
                                slot_name,
                                e
                            );
                            failed_packages
                                .push((package_name.clone(), "slot removal failed".to_string()));
                        }
                    }
                    continue;
                }
                if slot_info.source == PackageSource::Url {
                    match remove_url_package(history, &package_name, &slot_name, is_root) {
                        Ok(_) => {
                            tracing::info!(
                                "Successfully removed {} (slot: {})",
                                package_name,
                                slot_name
                            );
                            successfully_removed += 1;
                        }
                        Err(e) => {
                            tracing::error!(
                                "Failed to remove {} (slot: {}): {}",
                                package_name,
                                slot_name,
                                e
                            );
                            failed_packages
                                .push((package_name.clone(), "slot removal failed".to_string()));
                        }
                    }
                    continue;
                }

                if !is_root {
                    out.error(format!(
                        "Cannot remove '{}' - native packages require root privileges.",
                        package_name
                    ));
                    out.info("Run with sudo:  sudo ii --remove <package>");
                    failed_packages.push((
                        package_name.clone(),
                        "requires root (run with sudo)".to_string(),
                    ));
                    continue;
                }

                let mut pm =
                    PackageManagerExecutor::new(config)?.with_animation(config.loading_animation());
                if config.dry_run() {
                    pm = pm.with_dry_run();
                }

                match pm.remove(&[package_name.to_string()]).await {
                    Ok(_) => {
                        history.record_remove_for_installed(&package_name, Some(&slot_name))?;
                        tracing::info!(
                            "Successfully removed {} (slot: {})",
                            package_name,
                            slot_name
                        );
                        successfully_removed += 1;
                    }
                    Err(e) => {
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!(
                                "Failed to remove {} (slot: {}): {}",
                                package_name,
                                slot_name,
                                e
                            );
                        }
                        failed_packages
                            .push((package_name.clone(), "slot removal failed".to_string()));
                    }
                }
            } else {
                tracing::error!(
                    "Slot '{}' not found for package '{}'",
                    slot_name,
                    package_name
                );
                failed_packages.push((package_name.clone(), "slot not found".to_string()));
            }
        } else {
            // Remove default slot only
            if let Some(default_slot) = slot_manager.get_default_slot(&package_name)? {
                if matches!(
                    default_slot.source,
                    PackageSource::GitHub | PackageSource::GitLab
                ) {
                    match crate::app::git::remove_git_package(
                        history,
                        &package_name,
                        Some("default"),
                    ) {
                        Ok(_) => {
                            tracing::info!("Successfully removed {}", package_name);
                            successfully_removed += 1;
                        }
                        Err(e) => {
                            // Don't log error for user interrupts (Ctrl+C)
                            if !matches!(e, IiError::AbortedByUser) {
                                tracing::error!("Failed to remove {}: {}", package_name, e);
                            }
                            failed_packages
                                .push((package_name.to_string(), "git package".to_string()));
                        }
                    }
                    continue;
                }
                if default_slot.source == PackageSource::AppImage {
                    match crate::app::appimage::AppImageHandler::remove_installed_slot(
                        history,
                        &package_name,
                        Some("default"),
                    ) {
                        Ok(_) => {
                            tracing::info!("Successfully removed {}", package_name);
                            successfully_removed += 1;
                        }
                        Err(e) => {
                            // Don't log error for user interrupts (Ctrl+C)
                            if !matches!(e, IiError::AbortedByUser) {
                                tracing::error!("Failed to remove {}: {}", package_name, e);
                            }
                            failed_packages
                                .push((package_name.to_string(), "appimage package".to_string()));
                        }
                    }
                    continue;
                }
                if default_slot.source == PackageSource::Url {
                    match remove_url_package(history, &package_name, "default", is_root) {
                        Ok(_) => {
                            tracing::info!("Successfully removed {}", package_name);
                            successfully_removed += 1;
                        }
                        Err(e) => {
                            if !matches!(e, IiError::AbortedByUser) {
                                tracing::error!("Failed to remove {}: {}", package_name, e);
                            }
                            failed_packages
                                .push((package_name.to_string(), "url package".to_string()));
                        }
                    }
                    continue;
                }
            }

            if !is_root {
                out.error(format!(
                    "Cannot remove '{}' - native packages require root privileges.",
                    package_name
                ));
                out.info("Run with sudo:  sudo ii --remove <package>");
                failed_packages.push((
                    package_name.to_string(),
                    "requires root (run with sudo)".to_string(),
                ));
            } else {
                let mut pm =
                    PackageManagerExecutor::new(config)?.with_animation(config.loading_animation());
                if config.dry_run() {
                    pm = pm.with_dry_run();
                }

                match pm.remove(&[package_name.to_string()]).await {
                    Ok(_) => {
                        history.record_remove_for_installed(&package_name, Some("default"))?;
                        tracing::info!("Successfully removed {}", package_name);
                        successfully_removed += 1;
                    }
                    Err(e) => {
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!("Failed to remove {}: {}", package_name, e);
                        }
                        failed_packages.push((
                            package_name.to_string(),
                            "native package manager".to_string(),
                        ));
                    }
                }
            }
        }
    }

    // Success summary — only shown when ii managed non-native removals.
    // For native-only removals the PM already presented its own output.
    if has_non_native {
        tracing::info!("Successfully removed {} package(s)", successfully_removed);
        out.success(format!(
            "Successfully removed {} package(s)",
            successfully_removed
        ));
    }

    if !failed_packages.is_empty() {
        let error_msg = failed_packages
            .iter()
            .map(|(pkg, msg)| format!("{} ({})", pkg, msg))
            .collect::<Vec<_>>()
            .join(", ");
        tracing::debug!("Failed packages: {}", error_msg);
        out.error(&error_msg);
        return Err(IiError::PackageOperationFailed(error_msg));
    }

    Ok(())
}

/// Remove a URL-installed package (cleanup install dir, launcher, history)
fn remove_url_package(
    history: &mut History,
    package_name: &str,
    slot_name: &str,
    is_root: bool,
) -> Result<()> {
    // Determine install dir (mirrors url::install logic)
    let install_root = if is_root {
        PathBuf::from("/opt/ii/apps")
    } else {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("~/.local/share"))
            .join("ii/apps")
    };

    let install_dir = if slot_name == "default" {
        install_root.join(package_name)
    } else {
        install_root.join(format!("{}-{}", package_name, slot_name))
    };

    // Remove install directory
    if install_dir.exists() {
        fs::remove_dir_all(&install_dir).map_err(IiError::IoError)?;
    }

    // Remove launcher symlink
    let bin_dir = if is_root {
        PathBuf::from("/usr/local/bin")
    } else {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join(".local/bin")
    };
    let launcher_name = if slot_name == "default" {
        package_name.to_string()
    } else {
        format!("{}-{}", package_name, slot_name)
    };
    let launcher_path = bin_dir.join(&launcher_name);
    if launcher_path.exists() || launcher_path.symlink_metadata().is_ok() {
        let _ = fs::remove_file(&launcher_path);
    }

    // Record removal in history
    history.record_remove_for_installed(package_name, Some(slot_name))?;

    // Delete from new schema
    use crate::core::dal::PackageRepository;
    let pkg_repo = PackageRepository::new(&history.db);
    if let Some(pkg) = pkg_repo
        .get_by_identity(package_name, "url", "local-url", slot_name)
        .ok()
        .flatten()
    {
        pkg_repo.delete(pkg.id)?;
    }

    Ok(())
}

/// Purge packages workflow (remove + delete configs)
pub async fn purge(config: &Config, history: &mut History, packages: Vec<String>) -> Result<()> {
    tracing::info!("Purging packages: {:?}", packages);
    // Purge is currently aliased to remove - configs are handled by individual package managers
    remove(config, history, packages, false, PromptBehavior::default()).await
}

#[cfg(test)]
mod output_tests {
    use super::*;

    #[test]
    fn remove_summary_defaults_to_zero_counts() {
        let summary = RemoveSummary::default();
        assert_eq!(summary.remove_count, 0);
        assert_eq!(summary.dependency_count, 0);
        assert_eq!(summary.free_space_bytes, 0);
        assert!(summary.kept_configs_for.is_empty());
    }

    #[test]
    fn remove_entry_defaults_to_empty_strings() {
        let entry = RemovePackageEntry::default();
        assert!(entry.name.is_empty());
        assert!(entry.version.is_empty());
        assert!(entry.config_action.is_empty());
    }
}

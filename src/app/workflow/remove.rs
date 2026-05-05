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
    let slot_name = slot.unwrap_or("default");
    let row = history.db.query_row(
        "SELECT id, launcher_path FROM installed_packages
         WHERE name = ? AND slot = ? AND source = 'git-github'
         LIMIT 1",
        rusqlite::params![package_name, slot_name],
        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?)),
    );
    let (row_id, launcher_path) = match row {
        Ok(value) => value,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err(IiError::PackageNotInstalled(format!(
                "{}@{}",
                package_name, slot_name
            )))
        }
        Err(error) => return Err(IiError::DatabaseError(error)),
    };

    if let Some(path) = launcher_path {
        let binary = PathBuf::from(path);
        if binary.exists() && binary.is_file() {
            fs::remove_file(&binary).map_err(IiError::IoError)?;
        }
    }

    history.record_remove_for_installed(package_name, Some(slot_name))?;
    history.db.execute(
        "DELETE FROM installed_packages WHERE id = ?",
        rusqlite::params![row_id],
    )?;
    history.db.execute(
        "DELETE FROM git_packages WHERE name = ? AND source_type = 'git-github'",
        [package_name],
    )?;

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
    let mut non_native_packages: Vec<&String> = Vec::new();

    for package in &packages {
        let (prefix, _) = parse_cross_package_prefix(package);
        if prefix.is_some() {
            non_native_packages.push(package);
            continue;
        }
        match crate::core::models::package::PackageType::detect(package) {
            Ok(crate::core::models::package::PackageType::Native) => {
                native_packages.push(package.clone());
            }
            _ => non_native_packages.push(package),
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

        let mut pm = PackageManagerExecutor::new(config)?
            .with_animation(config.loading_animation());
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
                        tracing::error!("Failed to remove cross package {}: {}", package, e);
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

                // Use the package manager to remove each slot
                if !is_root {
                    out.error(format!(
                        "Cannot remove '{}' - native packages require root privileges.",
                        package_name
                    ));
                    out.info("Run with sudo:  sudo ii --remove <package>");
                    failed_packages
                        .push((package_name.clone(), "requires root (run with sudo)".to_string()));
                    continue;
                }

                let mut pm = PackageManagerExecutor::new(config)?
                    .with_animation(config.loading_animation());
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

                if !is_root {
                    out.error(format!(
                        "Cannot remove '{}' - native packages require root privileges.",
                        package_name
                    ));
                    out.info("Run with sudo:  sudo ii --remove <package>");
                    failed_packages
                        .push((package_name.clone(), "requires root (run with sudo)".to_string()));
                    continue;
                }

                let mut pm = PackageManagerExecutor::new(config)?
                    .with_animation(config.loading_animation());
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
            }

            if !is_root {
                out.error(format!(
                    "Cannot remove '{}' - native packages require root privileges.",
                    package_name
                ));
                out.info("Run with sudo:  sudo ii --remove <package>");
                failed_packages
                    .push((package_name.to_string(), "requires root (run with sudo)".to_string()));
            } else {
                let mut pm = PackageManagerExecutor::new(config)?
                    .with_animation(config.loading_animation());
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
        tracing::error!("{}", error_msg);
        out.error(&error_msg);
        return Err(IiError::PackageOperationFailed(error_msg));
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

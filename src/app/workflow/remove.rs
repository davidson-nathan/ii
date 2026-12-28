//! Remove workflow orchestration and output formatting.

use crate::app::common::slots::SlotManager;
use crate::backends::cli::PackageManagerExecutor;
use crate::cli::output::{CellColor, Column, Output, OutputStyle, Row, Table};
use crate::cli::prompts::{self, Prompt, PromptBehavior};
use crate::cli::render::non_native::{print_batch_tally, RemoveOperation};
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
        if packages.is_empty() {
            self.output.print("No packages selected for removal.");
            return;
        }

        if self.output.style() == OutputStyle::Compact {
            for package in packages {
                self.output.print(format!(
                    "- {} {} {}",
                    package.name,
                    package.version,
                    format_size(package.size_bytes)
                ));
            }
            self.output
                .print(format!("Total: {} removal(s)", packages.len()));
            return;
        }

        self.output.header("Packages to remove");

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
        if dependencies.is_empty() {
            self.output.print("No dependent packages will be removed.");
            return;
        }

        if self.output.style() == OutputStyle::Compact {
            for dependency in dependencies {
                self.output.print(format!(
                    "- {} {} {}",
                    dependency.name,
                    dependency.version,
                    format_size(dependency.size_bytes)
                ));
            }
            return;
        }

        self.output.subheader("Dependencies to remove");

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
        self.output.print(format!(
            "Removal total: {} package(s), {} dependencies, {} free space",
            summary.remove_count,
            summary.dependency_count,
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
    let package = pkg_repo.get_by_identity(package_name, "git-github", "git-github", slot_name)?;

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
    remove_with_mode(config, history, packages, all_slots, prompt_behavior, false).await
}

async fn remove_with_mode(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    all_slots: bool,
    prompt_behavior: PromptBehavior,
    purge: bool,
) -> Result<()> {
    if config.dry_run() {
        let out = Output::new();
        for package in &packages {
            out.info(format!(
                "Would {} {package}",
                if purge { "purge" } else { "remove" }
            ));
        }
        return Ok(());
    }
    tracing::info!("Removing packages: {:?}", packages);
    let assume_yes = prompt_behavior.auto_yes || prompt_behavior.no_confirm;

    let out = Output::new();
    let is_root = is_running_as_root();

    // Partition: native packages are batched into a single PM command;
    // everything else is processed individually by ii.
    let mut native_packages: Vec<String> = Vec::new();
    let mut non_native_packages: Vec<String> = Vec::new();

    let mut i = 0;
    while i < packages.len() {
        let package = &packages[i];
        if package.starts_with("github:") || package.starts_with("gitlab:") {
            non_native_packages.push(package.clone());
            i += 1;
            continue;
        }
        if let Some(name) = package.strip_prefix("sys:") {
            native_packages.push(name.to_string());
            i += 1;
            continue;
        }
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
                i += 1;
                continue;
            }
        }

        match crate::core::models::package::PackageType::detect(package) {
            Ok(crate::core::models::package::PackageType::Native) => {
                native_packages.push(package.clone());
            }
            _ => non_native_packages.push(package.to_string()),
        }
        i += 1;
    }

    let has_non_native = !non_native_packages.is_empty();

    tracing::info!("Removing {} package(s)", packages.len());
    if has_non_native {
        out.section_header(&format!("Removing {} package(s)", packages.len()));
    }

    // ii confirmation is only needed for non-native packages.
    // For native-only removals the native PM handles its own prompts.
    // Build path-aware remove operations from the install database when available.
    if has_non_native {
        let remove_operations = build_remove_operations(history, &non_native_packages);
        if !prompts::confirm_remove_detailed(
            &remove_operations,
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
            return Err(IiError::PrivilegeError(
                "Native package removal requires root privileges.".to_string(),
            ));
        }

        let mut pm = PackageManagerExecutor::new(config)?
            .with_animation(config.loading_animation())
            .with_auto_yes(assume_yes);
        if config.dry_run() {
            pm = pm.with_dry_run();
        }

        match remove_native(&pm, &native_packages, purge).await {
            Ok(_) => {
                for pkg in &native_packages {
                    if let Err(e) = history.record_remove_for_installed(pkg, None) {
                        tracing::error!("Failed to record removal of {}: {}", pkg, e);
                    }
                }
                tracing::info!("Removed {} native package(s)", native_packages.len());
                successfully_removed += native_packages.len();
            }
            Err(e) => return Err(e),
        }
    }

    // Process non-native packages individually through ii's slot-aware dispatch.
    for package in &non_native_packages {
        out.info(format!("Removing {package}..."));
        if let Some((selector, name)) = package.split_once(':') {
            let expected = match selector {
                "github" => Some(PackageSource::GitHub),
                "gitlab" => Some(PackageSource::GitLab),
                _ => None,
            };
            if let Some(expected) = expected {
                let (name, slot) = parse_package_and_slot(name);
                let matches: Vec<_> = history
                    .list_packages()?
                    .into_iter()
                    .filter(|p| {
                        p.name == name
                            && p.source.parse::<PackageSource>() == Ok(expected.clone())
                            && (all_slots || p.slot == slot.as_deref().unwrap_or("default"))
                    })
                    .collect();
                if matches.is_empty() {
                    return Err(IiError::PackageNotInstalled(package.clone()));
                }
                for installed in matches {
                    crate::app::git::remove_git_package(history, &name, Some(&installed.slot))?;
                    successfully_removed += 1;
                }
                continue;
            }
        }
        // Check for cross package prefixes (tar:, deb:, rpm:)
        let (prefix, _package_name) = parse_cross_package_prefix(package);

        if prefix == Some("lang") {
            let mut target = crate::app::language::workflow::parse(package)?;
            target.system = config.mode == crate::config::ConfigMode::System;
            crate::app::language::workflow::remove_target(
                config,
                history,
                target,
                prompt_behavior,
                true,
            )
            .await?;
            successfully_removed += 1;
            continue;
        }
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
                    failed_packages.push((
                        (*package).clone(),
                        format!("cross package ({pkg_type}): {e}"),
                    ));
                    continue;
                }
            }
        }

        // Parse package and slot from input (e.g., firefox@nightly)
        let (package_name, slot) = parse_package_and_slot(package);

        if package_name == "ii" {
            out.warning("WARNING: This will remove ii itself.");
            out.warning("After removal, you will not have the ii package manager available.");
            out.warning("Reinstall from https://github.com/davidson-nathan/ii/releases/latest");
            let confirmed = Prompt::new("Continue removing ii?")
                .default_no()
                .ask_behavior(prompt_behavior)?;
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
        let db_conn = crate::core::db::open(&config.db_path)?;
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
                                .push((package_name.clone(), format!("slot removal failed: {e}")));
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
                                .push((package_name.clone(), format!("slot removal failed: {e}")));
                        }
                    }
                    continue;
                }
                if slot_info.source == PackageSource::Url {
                    match remove_url_package(history, &package_name, &slot_info.slot) {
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
                                .push((package_name.clone(), format!("slot removal failed: {e}")));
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
                    out.info("Run with sudo: sudo ii remove <package>");
                    failed_packages.push((
                        package_name.clone(),
                        "requires root (run with sudo)".to_string(),
                    ));
                    continue;
                }

                let mut pm = PackageManagerExecutor::new(config)?
                    .with_animation(config.loading_animation())
                    .with_auto_yes(assume_yes);
                if config.dry_run() {
                    pm = pm.with_dry_run();
                }

                match remove_native(&pm, std::slice::from_ref(&package_name), purge).await {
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
                            .push((package_name.clone(), format!("slot removal failed: {e}")));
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
                                .push((package_name.clone(), format!("slot removal failed: {e}")));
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
                                .push((package_name.clone(), format!("slot removal failed: {e}")));
                        }
                    }
                    continue;
                }
                if slot_info.source == PackageSource::Url {
                    match remove_url_package(history, &package_name, &slot_name) {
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
                                .push((package_name.clone(), format!("slot removal failed: {e}")));
                        }
                    }
                    continue;
                }

                if !is_root {
                    out.error(format!(
                        "Cannot remove '{}' - native packages require root privileges.",
                        package_name
                    ));
                    out.info("Run with sudo: sudo ii remove <package>");
                    failed_packages.push((
                        package_name.clone(),
                        "requires root (run with sudo)".to_string(),
                    ));
                    continue;
                }

                let mut pm = PackageManagerExecutor::new(config)?
                    .with_animation(config.loading_animation())
                    .with_auto_yes(assume_yes);
                if config.dry_run() {
                    pm = pm.with_dry_run();
                }

                match remove_native(&pm, std::slice::from_ref(&package_name), purge).await {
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
                            .push((package_name.clone(), format!("slot removal failed: {e}")));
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
                                .push((package_name.to_string(), format!("git package: {e}")));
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
                                .push((package_name.to_string(), format!("appimage package: {e}")));
                        }
                    }
                    continue;
                }
                if default_slot.source == PackageSource::Url {
                    match remove_url_package(history, &package_name, "default") {
                        Ok(_) => {
                            tracing::info!("Successfully removed {}", package_name);
                            successfully_removed += 1;
                        }
                        Err(e) => {
                            if !matches!(e, IiError::AbortedByUser) {
                                tracing::error!("Failed to remove {}: {}", package_name, e);
                            }
                            failed_packages
                                .push((package_name.to_string(), format!("url package: {e}")));
                        }
                    }
                    continue;
                }
            } else if remove_non_native_slots(
                config,
                history,
                &package_name,
                &mut successfully_removed,
                &mut failed_packages,
            )
            .await
            {
                // No default slot exists, but the package is installed in
                // non-native slots (e.g. git/url/appimage with --slot).
                // Those are user-local removals and must not require root.
                continue;
            }

            if !is_root {
                out.error(format!(
                    "Cannot remove '{}' - native packages require root privileges.",
                    package_name
                ));
                out.info("Run with sudo: sudo ii remove <package>");
                failed_packages.push((
                    package_name.to_string(),
                    "requires root (run with sudo)".to_string(),
                ));
            } else {
                let mut pm = PackageManagerExecutor::new(config)?
                    .with_animation(config.loading_animation())
                    .with_auto_yes(assume_yes);
                if config.dry_run() {
                    pm = pm.with_dry_run();
                }

                match remove_native(&pm, std::slice::from_ref(&package_name), purge).await {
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
                            format!("native package manager: {e}"),
                        ));
                    }
                }
            }
        }
    }

    // Success summary: only shown when ii managed non-native removals.
    // For native-only removals the PM already presented its own output.
    if has_non_native {
        let failed = failed_packages.len();
        let total_attempted = successfully_removed + failed;
        tracing::info!(
            "Successfully removed {} package(s) (failed {})",
            successfully_removed,
            failed
        );
        print_batch_tally(
            &out,
            "Removed",
            successfully_removed,
            total_attempted,
            failed,
        );
    }

    if !failed_packages.is_empty() {
        let error_msg = failed_packages
            .iter()
            .map(|(pkg, msg)| format!("{} ({})", pkg, msg))
            .collect::<Vec<_>>()
            .join(", ");
        tracing::error!("Failed packages: {}", error_msg);
        return Err(IiError::PackageOperationFailed(format!(
            "Failed to remove: {error_msg}"
        )));
    }

    Ok(())
}

/// Build remove operations for confirmation (paths, slot, source when known).
fn build_remove_operations(history: &History, packages: &[String]) -> Vec<RemoveOperation> {
    let installed = history.list_packages().unwrap_or_default();
    let mut operations = Vec::with_capacity(packages.len());

    for package in packages {
        let (prefix, rest) = parse_cross_package_prefix(package);
        let bare = if rest.is_empty() {
            package.as_str()
        } else {
            rest
        };
        let (pkg_name, slot_opt) = parse_package_and_slot(bare);
        let has_explicit_slot = slot_opt.is_some();
        let slot_name = slot_opt.unwrap_or_else(|| "default".to_string());
        let source_kind = prefix.unwrap_or("managed").to_string();

        let match_pkg = installed.iter().find(|p| {
            p.name.eq_ignore_ascii_case(&pkg_name)
                && (!has_explicit_slot || p.slot == slot_name)
                && (prefix.is_none()
                    || p.source
                        .to_lowercase()
                        .contains(&source_kind.to_lowercase()))
        });

        let mut operation = RemoveOperation::new(source_kind, &pkg_name)
            .slot(&slot_name)
            .note("history will record remove");

        if let Some(info) = match_pkg {
            operation = operation.source(info.source.clone());
            if let Some(ref dir) = info.install_dir {
                operation = operation.path(dir.clone());
            }
            if let Some(ref launcher) = info.launcher_path {
                operation = operation.path(launcher.clone());
            }
            if let Some(ref desktop) = info.desktop_entry_path {
                operation = operation.path(format!("desktop: {}", desktop));
            }
        } else {
            operation = operation.note(format!("no install record found for '{}'", package));
        }

        operations.push(operation);
    }

    operations
}

/// Remove a URL-installed package (cleanup install dir, launcher, history)
fn remove_url_package(history: &mut History, package_name: &str, slot_name: &str) -> Result<()> {
    use rusqlite::OptionalExtension;

    let (id, install_dir, launcher_path): (i64, String, Option<String>) = history
        .db
        .query_row(
            "SELECT id, install_path, launcher_path FROM packages
             WHERE name = ? AND slot = ? AND source_type = 'url' AND status = 'installed'
             LIMIT 1",
            rusqlite::params![package_name, slot_name],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(IiError::DatabaseError)?
        .ok_or_else(|| IiError::PackageNotInstalled(format!("{package_name}@{slot_name}")))?;
    let install_dir = PathBuf::from(install_dir);
    let desktop_entries =
        crate::core::dal::PackageDesktopEntryRepository::new(&history.db).list_by_package_id(id)?;

    // Remove install directory
    if install_dir.exists() {
        fs::remove_dir_all(&install_dir).map_err(IiError::IoError)?;
    }

    if let Some(path) = launcher_path {
        let launcher = PathBuf::from(path);
        if launcher.symlink_metadata().is_ok() {
            fs::remove_file(launcher).map_err(IiError::IoError)?;
        }
    }
    for entry in desktop_entries {
        let path = PathBuf::from(entry.desktop_entry_path);
        if path.symlink_metadata().is_ok() {
            fs::remove_file(path).map_err(IiError::IoError)?;
        }
    }

    // Record removal in history
    history.record_remove_for_installed(package_name, Some(slot_name))?;

    crate::core::dal::PackageRepository::new(&history.db).delete(id)?;

    Ok(())
}

/// Remove all non-native (user-local) slots for a package when no default slot
/// exists (e.g. a package installed only via `--slot <name>`). Returns true if
/// at least one slot was removed. Native slots are left for the package manager.
async fn remove_non_native_slots(
    config: &Config,
    history: &mut History,
    package_name: &str,
    successfully_removed: &mut usize,
    failed_packages: &mut Vec<(String, String)>,
) -> bool {
    let db_conn = match crate::core::db::open(&config.db_path) {
        Ok(conn) => conn,
        Err(_) => return false,
    };
    let slot_manager = SlotManager::new(db_conn);
    let slots = match slot_manager.get_slots(package_name) {
        Ok(slots) => slots,
        Err(_) => return false,
    };

    let mut removed_any = false;
    for slot_info in slots {
        let result = if matches!(
            slot_info.source,
            PackageSource::GitHub | PackageSource::GitLab
        ) {
            crate::app::git::remove_git_package(history, package_name, Some(&slot_info.slot))
        } else if slot_info.source == PackageSource::AppImage {
            crate::app::appimage::AppImageHandler::remove_installed_slot(
                history,
                package_name,
                Some(&slot_info.slot),
            )
        } else if slot_info.source == PackageSource::Url {
            remove_url_package(history, package_name, &slot_info.slot)
        } else {
            // Native slot - leave for the package manager.
            continue;
        };

        match result {
            Ok(_) => {
                removed_any = true;
                *successfully_removed += 1;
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
                failed_packages.push((
                    package_name.to_string(),
                    format!("slot removal failed: {e}"),
                ));
            }
        }
    }
    removed_any
}

/// Purge packages workflow (remove + delete configs)
pub async fn purge(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    all_slots: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    tracing::info!("Purging packages: {:?}", packages);
    remove_with_mode(config, history, packages, all_slots, prompt_behavior, true).await
}

async fn remove_native(
    pm: &PackageManagerExecutor,
    packages: &[String],
    purge: bool,
) -> Result<()> {
    if purge {
        pm.purge(packages).await
    } else {
        pm.remove(packages).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_removal_deletes_files_and_only_the_matching_record() {
        let temp = tempfile::tempdir().unwrap();
        let mut history = History::new(&temp.path().join("history.db")).unwrap();
        crate::core::schema::SchemaManager::initialize(&history.db).unwrap();
        let install = temp.path().join("bat-smoke");
        fs::create_dir(&install).unwrap();
        let binary = install.join("bat");
        fs::write(&binary, "binary").unwrap();
        let launcher = temp.path().join("bat-smoke-link");
        std::os::unix::fs::symlink(&binary, &launcher).unwrap();
        let desktop = temp.path().join("bat.desktop");
        fs::write(&desktop, "desktop").unwrap();
        history
            .record_package(
                "",
                "bat",
                "1.0",
                "user",
                install.to_str(),
                launcher.to_str(),
                desktop.to_str(),
                "url",
                "smoke",
            )
            .unwrap();
        history
            .record_package(
                "another-url",
                "bat",
                "1.0",
                "user",
                Some("/other"),
                None,
                None,
                "url",
                "other",
            )
            .unwrap();
        remove_url_package(&mut history, "bat", "smoke").unwrap();
        assert!(!install.exists());
        assert!(launcher.symlink_metadata().is_err());
        assert!(!desktop.exists());
        let count: i64 = history
            .db
            .query_row(
                "SELECT COUNT(*) FROM packages WHERE name = 'bat' AND slot = 'smoke'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
        let remaining: i64 = history
            .db
            .query_row(
                "SELECT COUNT(*) FROM packages WHERE name = 'bat' AND slot = 'other'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(remaining, 1);
    }

    #[test]
    fn remove_package_entry_defaults() {
        let entry = RemovePackageEntry::default();
        assert!(entry.name.is_empty());
        assert_eq!(entry.size_bytes, 0);
    }

    #[test]
    fn remove_summary_tracks_counts() {
        let summary = RemoveSummary {
            remove_count: 2,
            dependency_count: 1,
            free_space_bytes: 4096,
            kept_configs_for: vec!["vim".to_string()],
        };
        assert_eq!(summary.remove_count, 2);
        assert_eq!(summary.dependency_count, 1);
        assert_eq!(summary.kept_configs_for, vec!["vim".to_string()]);
    }

    #[test]
    fn remove_output_handles_empty_package_list() {
        // Should not panic when rendering empty removal set
        let out = RemoveOutput::new();
        out.show_packages_to_remove(&[]);
        out.show_dependencies_to_remove(&[]);
    }
}

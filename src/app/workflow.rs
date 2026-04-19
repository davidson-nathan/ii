use crate::app::slots::SlotManager;
use crate::backends::native::detect::Distro;
use crate::backends::native::PackageManagerExecutor;
use crate::cli::output::Output;
use crate::cli::prompts::{self, Prompt, PromptBehavior};
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History, OperationDetails};
use crate::core::models::install_mode::InstallContext;
use crate::core::models::package::{InstallMode, PackageType};
use crate::core::repository_service::RepositoryService;
use crate::core::source::PackageSource;
use rusqlite::params;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::infra::progress::Spinner;

#[derive(Debug, Clone, Default)]
pub struct InstallOptions {
    pub slot: Option<String>,
    pub git: crate::app::cross_install::git::GitInstallOptions,
    pub prompt: PromptBehavior,
}

/// Parse package specification to extract prefix and package name
///
/// Returns (prefix, package_name) where prefix can be "tar", "deb", "rpm", or None
fn parse_cross_package_prefix(spec: &str) -> (Option<&str>, &str) {
    if let Some(rest) = spec.strip_prefix("tar:") {
        (Some("tar"), rest)
    } else if let Some(rest) = spec.strip_prefix("deb:") {
        (Some("deb"), rest)
    } else if let Some(rest) = spec.strip_prefix("rpm:") {
        (Some("rpm"), rest)
    } else if let Some(rest) = spec.strip_prefix("git:") {
        (Some("git"), rest)
    } else if let Some(rest) = spec.strip_prefix("tarball:") {
        (Some("tar"), rest)
    } else {
        (None, spec)
    }
}

/// Determine the package source based on package type and prefix
fn detect_package_source(prefix: Option<&str>, package_type: &PackageType) -> PackageSource {
    if let Some(pkg_type) = prefix {
        match pkg_type {
            "tar" => PackageSource::CrossTar,
            "deb" => PackageSource::CrossDeb,
            "rpm" => PackageSource::CrossRpm,
            "git" => PackageSource::GitHub,
            _ => PackageSource::Native,
        }
    } else {
        match package_type {
            PackageType::Native => PackageSource::Native,
            PackageType::Flatpak => PackageSource::Flatpak,
            PackageType::AppImage => PackageSource::AppImage,
            PackageType::CrossDistro => PackageSource::CrossDeb, // Default, will be detected properly
            PackageType::Build => PackageSource::CrossTar,
            PackageType::Tarball => PackageSource::CrossTar,
            PackageType::DebFile => PackageSource::CrossDeb,
            PackageType::RpmFile => PackageSource::CrossRpm,
        }
    }
}

/// Safely check if the current process is running as root
fn is_running_as_root() -> bool {
    crate::security::Security::is_root()
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::parse_cross_package_prefix;

    #[test]
    fn parse_cross_package_prefix_detects_all_supported_prefixes() {
        assert_eq!(
            parse_cross_package_prefix("tar:vscode"),
            (Some("tar"), "vscode")
        );
        assert_eq!(
            parse_cross_package_prefix("deb:curl"),
            (Some("deb"), "curl")
        );
        assert_eq!(
            parse_cross_package_prefix("rpm:nginx"),
            (Some("rpm"), "nginx")
        );
        assert_eq!(
            parse_cross_package_prefix("git:https://github.com/sharkdp/bat"),
            (Some("git"), "https://github.com/sharkdp/bat")
        );
        assert_eq!(
            parse_cross_package_prefix("tarball:zed"),
            (Some("tar"), "zed")
        );
    }

    #[test]
    fn parse_cross_package_prefix_leaves_plain_package_names_unchanged() {
        assert_eq!(parse_cross_package_prefix("vim"), (None, "vim"));
    }

    #[test]
    fn parse_cross_package_prefix_tarball_alias() {
        // tarball: should be converted to tar
        assert_eq!(
            parse_cross_package_prefix("tarball:vscode"),
            (Some("tar"), "vscode")
        );
    }

    #[test]
    fn parse_cross_package_prefix_empty_package_name() {
        // Edge case: just a prefix
        assert_eq!(parse_cross_package_prefix("deb:"), (Some("deb"), ""));
    }

    #[test]
    fn parse_cross_package_prefix_special_chars_in_name() {
        // Package names with special characters
        assert_eq!(
            parse_cross_package_prefix("deb:package-name"),
            (Some("deb"), "package-name")
        );
        assert_eq!(
            parse_cross_package_prefix("rpm:package_name"),
            (Some("rpm"), "package_name")
        );
    }
}

/// Install packages workflow
pub async fn install(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    pm: PackageManagerExecutor,
    cli_user: bool,
    cli_system: bool,
    options: InstallOptions,
) -> Result<()> {
    let slot = options.slot;
    let git_options = options.git;
    let prompt_behavior = options.prompt;
    let is_root = is_running_as_root();

    tracing::info!("Installing packages: {:?}", packages);
    if crate::infra::debug::is_enabled() {
        crate::infra::debug::log(
            "workflow.install",
            &format!(
                "packages={:?} slot={:?} is_root={}",
                packages, slot, is_root
            ),
        );
    }

    // Create repository service with a new connection to the same database
    let db_conn = rusqlite::Connection::open(&config.db_path).map_err(IiError::DatabaseError)?;
    let db_arc = Arc::new(Mutex::new(db_conn));
    let repository_service = RepositoryService::new(Arc::clone(&db_arc));

    // Create slot manager for slot handling (use separate connection)
    let slot_db_conn =
        rusqlite::Connection::open(&config.db_path).map_err(IiError::DatabaseError)?;
    let slot_manager = SlotManager::new(slot_db_conn);

    let distro = Distro::detect()?;
    let _can_build = matches!(distro, Distro::Arch | Distro::Manjaro | Distro::EndeavourOS);

    let out = Output::new();

    // Print initial message
    tracing::info!("Installing {} package(s)", packages.len());
    out.section_header(&format!("Installing {} package(s)", packages.len()));

    if !prompts::confirm_install(
        &packages,
        prompt_behavior.auto_yes,
        prompt_behavior.no_confirm,
    )? {
        tracing::warn!("Installation cancelled by user.");
        out.warning("Installation cancelled by user.");
        return Ok(());
    }

    let mut failed_packages: Vec<(String, String)> = Vec::new();

    for package in &packages {
        // Check for cross package prefixes (tar:, deb:, rpm:)
        // These should bypass the install system and go directly to cross package operations
        let (prefix, _package_name) = parse_cross_package_prefix(package);

        if let Some(pkg_type) = prefix {
            if crate::infra::debug::is_enabled() {
                crate::infra::debug::log(
                    "workflow.install",
                    &format!(
                        "dispatch_cross_direct package={} type={}",
                        package, pkg_type
                    ),
                );
            }

            let install_result = crate::app::cross_install::install_cross_package_direct(
                config,
                history,
                package,
                pkg_type,
                &repository_service,
                crate::app::cross_install::DirectInstallOptions {
                    git_options: &git_options,
                    slot: slot.as_deref(),
                    prompt_behavior,
                    component: git_options.component.as_deref(),
                    link_all_binaries: git_options.link_all_binaries,
                    create_desktop: git_options.create_desktop,
                },
            )
            .await;

            match install_result {
                Ok(_) => {
                    let pkg_type_label = if pkg_type == "git" {
                        "git package"
                    } else {
                        "cross package"
                    };
                    tracing::info!("Successfully installed {}: {}", pkg_type_label, package);
                    continue;
                }
                Err(e) => {
                    let pkg_type_label = if pkg_type == "git" {
                        "git package"
                    } else {
                        "cross package"
                    };
                    tracing::error!("Failed to install {}: {} - {}", pkg_type_label, package, e);
                    failed_packages.push((package.clone(), pkg_type_label.to_string()));
                    continue;
                }
            }
        }

        // Extract package name early for better spinner messages
        let mut package_name =
            crate::core::models::package::PackageType::extract_package_name(package).to_string();

        // Detect package type
        let package_type = PackageType::detect(package)?;
        if package_type == PackageType::AppImage {
            package_name = crate::app::cross_install::appimage::infer_package_name(package);
        }

        // Detect package source
        let source = detect_package_source(prefix, &package_type);

        // Handle slot detection for the package
        let mut slot_name = "default".to_string();
        if let Some(ref requested_slot) = slot {
            // Validate slot name if provided
            if let Err(e) = SlotManager::validate_slot_name(requested_slot) {
                tracing::error!("Invalid slot name: {}", e);
                failed_packages.push((package.clone(), "invalid slot name".to_string()));
                continue;
            }
            // Check if source supports slots
            if !source.supports_slots() {
                tracing::warn!(
                    "Package source '{}' does not support slots, ignoring --slot flag",
                    source
                );
                out.warning(format!(
                    "Package source '{}' does not support slots, ignoring --slot.",
                    source
                ));
            } else {
                slot_name = requested_slot.clone();
            }
        }

        // Determine install mode
        let context = InstallContext::determine(&package_type, cli_user, cli_system, is_root)?;

        // Use cross-install spinner style for CrossDistro packages
        let spinner = if package_type == PackageType::CrossDistro {
            Spinner::start_with_options(
                format!("Searching for '{}' in all repositories...", package_name),
                crate::app::cross_install::cross_spinner_options(config),
            )
        } else {
            Spinner::start_with_options(
                format!("Preparing installation for '{}'", package_name),
                config.spinner_options(),
            )
        };

        // Check for conflicts (only for packages that support slots) - after spinner is created
        if source.supports_slots() {
            // Determine the slot to use
            match slot_manager.determine_slot(&package_name, &source, slot.as_deref()) {
                Ok(determined_slot) => {
                    slot_name = determined_slot;
                }
                Err(e) => {
                    spinner.clear();
                    tracing::error!("{}", e);
                    failed_packages.push((package.clone(), "conflict".to_string()));
                    spinner.fail(format!("Failed to install '{}'", package_name));
                    continue;
                }
            }
        };

        // Show warning if needed
        if let Some(warning) = context.should_warn() {
            spinner.clear();
            tracing::warn!("{}", warning);
            out.warning(warning);
            out.info(format!(
                "Installing to {} (system-wide)",
                context.install_path
            ));

            let proceed = Prompt::new("Do you want to continue?")
                .default_no()
                .ask(prompt_behavior.auto_yes, prompt_behavior.no_confirm)?;
            if !proceed {
                tracing::warn!("Installation cancelled by user.");
                out.warning("Installation cancelled by user.");
                failed_packages.push((package.clone(), "cancelled".to_string()));
                continue;
            }
        }

        // Show installation info
        if package_type != PackageType::CrossDistro {
            spinner.clear();
            let mode_label = if context.mode == InstallMode::System {
                "system-wide"
            } else {
                "user-local"
            };
            tracing::info!(
                "Installing {} to {} ({})",
                package_name,
                context.install_path,
                mode_label
            );
            out.info(format!(
                "Installing {} to {} ({})",
                package_name, context.install_path, mode_label
            ));
        }

        // Prepare context-aware Package Manager Executor
        let ctx_pm = pm.clone().without_sudo();

        // Perform installation based on package type
        match package_type {
            PackageType::Native => {
                spinner.set_message("Installing via native package manager...");
                match ctx_pm.install(std::slice::from_ref(package)).await {
                    Ok(_) => {
                        history.record_install_native(package, None, None)?;
                        tracing::info!(
                            "Successfully installed {} via native package manager",
                            package
                        );
                        spinner.success(format!("Installed '{}'", package));
                    }
                    Err(e) => {
                        tracing::error!("Failed to install {}: {}", package, e);
                        failed_packages
                            .push((package.clone(), "native package manager".to_string()));
                        spinner.fail(format!("Failed to install '{}'", package));
                    }
                }
            }
            PackageType::Flatpak => {
                let user_mode = context.mode == InstallMode::User;
                spinner.set_message("Installing Flatpak package...");
                match ctx_pm.install_flatpak(package, user_mode).await {
                    Ok(_) => {
                        history.record_install_flatpak(
                            package,
                            None,
                            Some(OperationDetails::flatpak("flathub", "stable")),
                        )?;
                        tracing::info!("Successfully installed Flatpak package {}", package);
                        spinner.success(format!("Installed '{}'", package));
                    }
                    Err(e) => {
                        tracing::error!("Failed to install Flatpak {}: {}", package, e);
                        failed_packages.push((package.clone(), "Flatpak".to_string()));
                        spinner.fail(format!("Failed to install '{}'", package));
                    }
                }
            }
            PackageType::AppImage => {
                spinner.set_message("Installing AppImage...");
                let system_mode = context.mode == InstallMode::System;
                let appimage_handler = crate::app::cross_install::appimage::AppImageHandler::new(
                    config,
                    system_mode,
                    config.dry_run(),
                );

                match appimage_handler
                    .install(package, &package_name, Some(&slot_name))
                    .await
                {
                    Ok(install_result) => {
                        let row_id = history.record_package(
                            "appimage",
                            &install_result.package_name,
                            &install_result.version,
                            if system_mode { "system" } else { "user" },
                            Some(&install_result.install_path),
                            Some(&install_result.launcher_path),
                            Some(&install_result.desktop_entry_path),
                        )?;

                        history.db.execute(
                            "UPDATE installed_packages SET source = ?, slot = ? WHERE id = ?",
                            params!["appimage", install_result.slot.as_str(), row_id],
                        )?;
                        history.record_install_appimage(
                            &install_result.package_name,
                            Some(install_result.slot.as_str()),
                            Some(&install_result.version),
                            Some(OperationDetails::appimage(
                                install_result
                                    .source_url
                                    .clone()
                                    .unwrap_or_else(|| package.clone()),
                                Some(install_result.install_path.clone()),
                                Some(install_result.launcher_path.clone()),
                                Some(install_result.desktop_entry_path.clone()),
                            )),
                        )?;

                        tracing::info!(
                            "Successfully installed AppImage {} (slot: {})",
                            install_result.package_name,
                            slot_name
                        );
                        spinner.success(format!(
                            "Installed '{}@{}'",
                            install_result.package_name, slot_name
                        ));
                    }
                    Err(e) => {
                        tracing::error!("Failed to install AppImage {}: {}", package_name, e);
                        failed_packages.push((package.clone(), "AppImage".to_string()));
                        spinner.fail(format!("Failed to install '{}'", package));
                    }
                }
            }
            PackageType::Tarball => {
                spinner.set_message("Installing tarball...");
                match ctx_pm.install_tarball(package, &context.install_path).await {
                    Ok(_) => {
                        history.record_install_cross(
                            Action::InstallCross,
                            package,
                            PackageSource::CrossTar,
                            Some(&slot_name),
                            None,
                            Some(OperationDetails::cross_tar(
                                package.clone(),
                                Some(context.install_path.clone()),
                                None,
                                None,
                                Vec::new(),
                            )),
                        )?;
                        tracing::info!("Successfully installed tarball {}", package);
                        spinner.success(format!("Installed '{}'", package));
                    }
                    Err(e) => {
                        tracing::error!("Failed to install tarball {}: {}", package, e);
                        failed_packages.push((package.clone(), "tarball".to_string()));
                        spinner.fail(format!("Failed to install '{}'", package));
                    }
                }
            }
            PackageType::CrossDistro => {
                // Cross-install handles its own spinners, so clear ours
                spinner.clear();
                match crate::app::cross_install::install_cross_packages(
                    config,
                    history,
                    std::slice::from_ref(package),
                    &repository_service,
                    prompt_behavior,
                    false, // makepkg flag - not supported in workflow
                )
                .await
                {
                    Ok(_) => {
                        // Success message is already shown by cross_install
                    }
                    Err(e) => {
                        tracing::error!(
                            "Failed to install cross-distro package {}: {}",
                            package_name,
                            e
                        );
                        failed_packages.push((package.clone(), "cross-distro".to_string()));
                    }
                }
            }
            PackageType::Build => {
                tracing::warn!(
                    "Build package type not applicable for install command: {}",
                    package
                );
                failed_packages.push((package.clone(), "build".to_string()));
                spinner.fail(format!("Failed to install '{}'", package));
            }
            PackageType::DebFile => {
                spinner.set_message("Installing local .deb file...");
                match crate::backends::cross::install_deb_file(config, package).await {
                    Ok(_) => {
                        history.record_install_cross(
                            Action::InstallCross,
                            package,
                            PackageSource::CrossDeb,
                            Some("default"),
                            None,
                            Some(OperationDetails::cross_deb(
                                package.clone(),
                                None,
                                None,
                                None,
                                Vec::new(),
                            )),
                        )?;
                        tracing::info!("Successfully installed .deb file {}", package);
                        spinner.success(format!("Installed '{}'", package));
                    }
                    Err(e) => {
                        tracing::error!("Failed to install .deb file {}: {}", package, e);
                        failed_packages.push((package.clone(), ".deb file".to_string()));
                        spinner.fail(format!("Failed to install '{}'", package));
                    }
                }
            }
            PackageType::RpmFile => {
                spinner.set_message("Installing local .rpm file...");
                match crate::backends::cross::install_rpm_file(config, package).await {
                    Ok(_) => {
                        history.record_install_cross(
                            Action::InstallCross,
                            package,
                            PackageSource::CrossRpm,
                            Some("default"),
                            None,
                            Some(OperationDetails::cross_rpm(
                                package.clone(),
                                None,
                                None,
                                None,
                                Vec::new(),
                            )),
                        )?;
                        tracing::info!("Successfully installed .rpm file {}", package);
                        spinner.success(format!("Installed '{}'", package));
                    }
                    Err(e) => {
                        tracing::error!("Failed to install .rpm file {}: {}", package, e);
                        failed_packages.push((package.clone(), ".rpm file".to_string()));
                        spinner.fail(format!("Failed to install '{}'", package));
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
        tracing::error!("{}", error_msg);
        out.error(&error_msg);
        return Err(IiError::PackageNotFoundInRepo(
            failed_packages[0].0.clone(),
            error_msg,
        ));
    }

    // Show success message
    tracing::info!("Successfully installed {} package(s)", packages.len());
    out.success(format!(
        "Successfully installed {} package(s)",
        packages.len()
    ));

    Ok(())
}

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

    // Print initial message
    tracing::info!("Removing {} package(s)", packages.len());
    out.section_header(&format!("Removing {} package(s)", packages.len()));

    if !prompts::confirm_remove(
        &packages,
        prompt_behavior.auto_yes,
        prompt_behavior.no_confirm,
    )? {
        tracing::warn!("Removal cancelled by user.");
        out.warning("Removal cancelled by user.");
        return Ok(());
    }

    let mut successfully_removed = 0;
    let mut failed_packages: Vec<(String, String)> = Vec::new();

    for package in &packages {
        // Check for cross package prefixes (tar:, deb:, rpm:)
        // These should bypass the install system and go directly to cross package operations
        let (prefix, _package_name) = parse_cross_package_prefix(package);

        if let Some(pkg_type) = prefix {
            // Direct cross package removal - bypass the install system
            match crate::app::cross_install::remove_cross_package_direct(
                config, history, package, pkg_type,
            )
            .await
            {
                Ok(_) => {
                    tracing::info!("Successfully removed cross package: {}", package);
                    successfully_removed += 1;
                    continue;
                }
                Err(e) => {
                    tracing::error!("Failed to remove cross package {}: {}", package, e);
                    failed_packages
                        .push((package.clone(), format!("cross package ({})", pkg_type)));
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
                    match crate::app::cross_install::git::remove_git_package(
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
                    match crate::app::cross_install::appimage::AppImageHandler::remove_installed_slot(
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
                let mut pm = PackageManagerExecutor::new(config)?
                    .with_animation(config.loading_animation())
                    .with_silent();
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
            }
        } else if let Some(slot_name) = slot {
            // Remove specific slot
            if let Some(slot_info) = slot_manager.get_slot(&package_name, &slot_name)? {
                if matches!(
                    slot_info.source,
                    PackageSource::GitHub | PackageSource::GitLab
                ) {
                    match crate::app::cross_install::git::remove_git_package(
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
                    match crate::app::cross_install::appimage::AppImageHandler::remove_installed_slot(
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

                let mut pm = PackageManagerExecutor::new(config)?
                    .with_animation(config.loading_animation())
                    .with_silent();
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
                    match crate::app::cross_install::git::remove_git_package(
                        history,
                        &package_name,
                        Some("default"),
                    ) {
                        Ok(_) => {
                            tracing::info!("Successfully removed {}", package_name);
                            successfully_removed += 1;
                        }
                        Err(e) => {
                            tracing::error!("Failed to remove {}: {}", package_name, e);
                            failed_packages
                                .push((package_name.to_string(), "git package".to_string()));
                        }
                    }
                    continue;
                }
                if default_slot.source == PackageSource::AppImage {
                    match crate::app::cross_install::appimage::AppImageHandler::remove_installed_slot(
                        history,
                        &package_name,
                        Some("default"),
                    ) {
                        Ok(_) => {
                            tracing::info!("Successfully removed {}", package_name);
                            successfully_removed += 1;
                        }
                        Err(e) => {
                            tracing::error!("Failed to remove {}: {}", package_name, e);
                            failed_packages
                                .push((package_name.to_string(), "appimage package".to_string()));
                        }
                    }
                    continue;
                }
            }

            let mut pm = PackageManagerExecutor::new(config)?
                .with_animation(config.loading_animation())
                .with_silent();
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
                    tracing::error!("Failed to remove {}: {}", package_name, e);
                    failed_packages.push((
                        package_name.to_string(),
                        "native package manager".to_string(),
                    ));
                }
            }
        }
    }

    // Print success message with appropriate color for removal
    if successfully_removed > 0 {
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
        out.error(error_msg);
    }

    Ok(())
}

/// Purge packages workflow
pub async fn purge(config: &Config, history: &History, packages: Vec<String>) -> Result<()> {
    let mut pm = PackageManagerExecutor::new(config)?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Purging packages: {:?}", packages);

    for package in &packages {
        match pm.purge(std::slice::from_ref(package)).await {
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
pub async fn update(
    config: &Config,
    history: &History,
    packages: Vec<String>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    if !packages.is_empty() {
        return update_selected_packages(config, history, packages, prompt_behavior).await;
    }

    let mut pm = PackageManagerExecutor::new(config)?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    let out = Output::new();

    tracing::info!("Updating all packages");
    out.section_header("Updating all packages");
    out.info("Starting full system upgrade...");

    let update_targets = vec!["all installed packages".to_string()];
    if !prompts::confirm_update(
        &update_targets,
        prompt_behavior.auto_yes,
        prompt_behavior.no_confirm,
    )? {
        tracing::warn!("Update cancelled by user.");
        out.warning("Update cancelled by user.");
        return Ok(());
    }

    match pm.update().await {
        Ok(_) => {
            tracing::info!("Package lists updated successfully");
            out.info("Package lists updated successfully");
        }
        Err(e) => {
            tracing::error!("Failed to update: {}", e);
            out.error(format!("Failed to update: {}", e));
            return Err(e);
        }
    }

    // For package managers where update already includes upgrade (pacman, dnf), skip separate upgrade
    if !pm.update_includes_upgrade() {
        match pm.upgrade().await {
            Ok(_) => {
                history.record_update("system-upgrade", None)?;
                tracing::info!("Successfully upgraded all packages");
                out.success("Successfully upgraded all packages");
            }
            Err(e) => {
                tracing::error!("Failed to upgrade: {}", e);
                out.error(format!("Failed to upgrade: {}", e));
                return Err(e);
            }
        }
    } else {
        history.record_update("system-upgrade", None)?;
        tracing::info!("Successfully upgraded all packages");
        out.success("Successfully upgraded all packages");
    }

    Ok(())
}

async fn update_selected_packages(
    config: &Config,
    history: &History,
    packages: Vec<String>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let out = Output::new();
    if !prompts::confirm_update(
        &packages,
        prompt_behavior.auto_yes,
        prompt_behavior.no_confirm,
    )? {
        out.warning("Update cancelled by user.");
        return Ok(());
    }

    for package in packages {
        if package == "ii" {
            update_self_package(config, history).await?;
        } else {
            return Err(IiError::InvalidOperation(format!(
                "package-targeted updates currently support only 'ii'. Use 'ii cross update {0}' for cross packages or 'ii update' for full system upgrades.",
                package
            )));
        }
    }

    Ok(())
}

async fn update_self_package(config: &Config, history: &History) -> Result<()> {
    let out = Output::new();
    const OFFICIAL_REPO: &str = "https://github.com/nathansandev/ii";

    let installed = history.db.query_row(
        "SELECT version, source, launcher_path, repo_name
         FROM installed_packages
         WHERE name = 'ii' AND slot = 'default'
         LIMIT 1",
        [],
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        },
    );

    let (current_version, source, launcher_path, repo_name) = match installed {
        Ok(value) => value,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err(IiError::PackageNotInstalled("ii".to_string()))
        }
        Err(error) => return Err(IiError::DatabaseError(error)),
    };

    if source != "git-github" {
        return Err(IiError::InvalidOperation(
            "ii can only self-update when registered as a git-github package".to_string(),
        ));
    }

    let repository_url = if let Some(name) = repo_name {
        history
            .db
            .query_row(
                "SELECT url FROM repositories WHERE name = ? LIMIT 1",
                [name],
                |row| row.get::<_, String>(0),
            )
            .unwrap_or_else(|_| OFFICIAL_REPO.to_string())
    } else {
        OFFICIAL_REPO.to_string()
    };

    let checker = crate::app::git_update::checker::UpdateChecker::new(Duration::from_secs(300))?;
    let latest = checker.check_latest(&repository_url, false).await?;
    if !matches!(
        checker.compare_versions(&current_version, &latest.version),
        crate::core::history::VersionCompare::Greater
    ) {
        out.info(format!("ii is already up to date ({})", current_version));
        return Ok(());
    }

    let release_asset =
        select_self_release_asset(&latest.release, &latest.version).ok_or_else(|| {
            IiError::PackageOperationFailed(
                "no matching release asset found for ii self-update".to_string(),
            )
        })?;
    let checksum_asset = latest
        .release
        .assets
        .iter()
        .find(|asset| asset.name.eq_ignore_ascii_case("SHA256SUMS"))
        .ok_or_else(|| {
            IiError::VerificationFailed("release checksum asset SHA256SUMS not found".to_string())
        })?;

    let mut downloader =
        crate::app::tar_install::downloader::TarDownloader::new(Some(config.rate_limiter.clone()));
    let verifier = crate::app::tar_install::verifier::TarVerifier::new();
    let checksum_text = downloader
        .download_to_string(&checksum_asset.download_url)
        .await
        .map_err(convert_tar_error)?;
    let checksum = crate::app::tar_install::verifier::TarVerifier::parse_shasums256(
        &checksum_text,
        &release_asset.name,
    )
    .ok_or_else(|| {
        IiError::VerificationFailed(format!(
            "checksum entry not found for release asset {}",
            release_asset.name
        ))
    })?;

    let temp = tempfile::tempdir().map_err(IiError::IoError)?;
    let archive_path = temp.path().join(&release_asset.name);
    downloader
        .download(&release_asset.download_url, &archive_path, Some(&checksum))
        .await
        .map_err(convert_tar_error)?;
    verifier
        .verify(&archive_path, &checksum)
        .map_err(convert_tar_error)?;

    let extracted_binary = extract_ii_binary_from_archive(&archive_path, temp.path())?;
    let target_binary = if let Some(path) = launcher_path {
        PathBuf::from(path)
    } else {
        std::env::current_exe().map_err(IiError::IoError)?
    };
    replace_binary_atomically(&target_binary, &extracted_binary)?;

    history.update_package_version("ii", &latest.version)?;
    let install_path = target_binary
        .parent()
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default();
    let binary_path = target_binary.to_string_lossy().to_string();
    history.upsert_git_package_metadata(
        "ii",
        "git-github",
        &repository_url,
        &latest.version,
        None,
        &install_path,
        &binary_path,
        None,
        Some(&checksum),
        true,
        None,
        None,
        "default",
    )?;
    history.record_update(
        "ii",
        Some(&format!("{} -> {}", current_version, latest.version)),
    )?;

    out.success(format!(
        "Updated ii from {} to {}",
        current_version, latest.version
    ));
    Ok(())
}

fn select_self_release_asset<'a>(
    release: &'a crate::app::cross_install::git::GitRelease,
    version: &str,
) -> Option<&'a crate::app::cross_install::git::GitAsset> {
    let suffix = match Distro::detect_simple().as_str() {
        "arch" | "manjaro" | "endeavouros" => "arch",
        "debian" | "ubuntu" | "linuxmint" | "pop" => "debian",
        "fedora" | "rhel" | "centos" | "rocky" | "alma" => "fedora",
        "opensuse" | "sles" => "opensuse",
        _ => "static",
    };

    let preferred_name = format!("ii-{}-x86_64-{}.tar.gz", version, suffix);
    let static_name = format!("ii-{}-x86_64-static.tar.gz", version);
    release
        .assets
        .iter()
        .find(|asset| asset.name == preferred_name)
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|asset| asset.name == static_name)
        })
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|asset| asset.name.contains("x86_64") && asset.name.ends_with(".tar.gz"))
        })
}

fn extract_ii_binary_from_archive(archive_path: &Path, work_dir: &Path) -> Result<PathBuf> {
    let extract_root = work_dir.join("ii-self-update");
    fs::create_dir_all(&extract_root).map_err(IiError::IoError)?;
    let installer = crate::app::tar_install::installer::TarInstaller::new();
    installer
        .extract(archive_path, &extract_root)
        .map_err(convert_tar_error)?;

    find_file_recursive(&extract_root, "ii", 4).ok_or_else(|| {
        IiError::PackageOperationFailed("updated ii binary was not found in archive".to_string())
    })
}

fn find_file_recursive(root: &Path, file_name: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    for entry in fs::read_dir(root).ok()? {
        let entry = entry.ok()?;
        let path = entry.path();
        if path.is_file() {
            let matches = path
                .file_name()
                .and_then(|value| value.to_str())
                .map(|value| value == file_name)
                .unwrap_or(false);
            if matches {
                return Some(path);
            }
            continue;
        }
        if path.is_dir() {
            if let Some(found) = find_file_recursive(&path, file_name, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn replace_binary_atomically(target_binary: &Path, new_binary: &Path) -> Result<()> {
    let temp_target = target_binary.with_extension("ii.new");
    let backup_target = target_binary.with_extension("ii.backup");

    fs::copy(new_binary, &temp_target).map_err(IiError::IoError)?;
    let mut perms = fs::metadata(&temp_target)
        .map_err(IiError::IoError)?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&temp_target, perms).map_err(IiError::IoError)?;

    if target_binary.exists() {
        fs::copy(target_binary, &backup_target).map_err(IiError::IoError)?;
    }

    if let Err(error) = fs::rename(&temp_target, target_binary) {
        if backup_target.exists() {
            let _ = fs::rename(&backup_target, target_binary);
        }
        return Err(IiError::IoError(error));
    }

    if backup_target.exists() {
        let _ = fs::remove_file(backup_target);
    }
    Ok(())
}

fn convert_tar_error(error: crate::app::tar_install::TarInstallError) -> IiError {
    match error {
        crate::app::tar_install::TarInstallError::Ii(inner) => inner,
        crate::app::tar_install::TarInstallError::Io(inner) => IiError::IoError(inner),
        crate::app::tar_install::TarInstallError::Database(inner) => IiError::DatabaseError(inner),
        crate::app::tar_install::TarInstallError::Checksum(message)
        | crate::app::tar_install::TarInstallError::Install(message)
        | crate::app::tar_install::TarInstallError::InvalidMetadata(message) => {
            IiError::PackageOperationFailed(message)
        }
    }
}

/// Refresh package manager cache workflow
pub async fn refresh(config: &Config, prompt_behavior: PromptBehavior) -> Result<()> {
    let is_root = is_running_as_root();
    let out = Output::new();

    // Check if running as root and warn user
    if is_root {
        tracing::warn!("The 'refresh' command should NOT be run as root/sudo.");
        out.warning("The 'refresh' command should NOT be run as root/sudo.");
        out.warning("Running refresh as root is unnecessary and may cause issues.");
        let proceed = Prompt::new("Do you want to continue anyway?")
            .default_no()
            .ask(prompt_behavior.auto_yes, prompt_behavior.no_confirm)?;
        if !proceed {
            tracing::warn!("Refresh cancelled by user.");
            out.warning("Refresh cancelled by user.");
            return Err(IiError::PrivilegeError(
                "Refresh cancelled: Running as root is not recommended for refresh command"
                    .to_string(),
            ));
        }
    }

    let mut pm = PackageManagerExecutor::new(config)?.with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Refreshing package cache");
    out.section_header("Refreshing package cache...");

    match pm.refresh().await {
        Ok(_) => {
            tracing::info!("Successfully refreshed package cache");
            out.success("Successfully refreshed package cache");
        }
        Err(e) => {
            tracing::error!("Failed to refresh: {}", e);
            out.error(format!("Failed to refresh: {}", e));
            return Err(e);
        }
    }

    Ok(())
}

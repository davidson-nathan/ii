//! Install workflow orchestration

use crate::app::common::slots::SlotManager;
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
use std::sync::{Arc, Mutex};

use crate::infra::progress::Spinner;

use super::{detect_package_source, is_running_as_root, parse_cross_package_prefix};

#[derive(Debug, Clone, Default)]
pub struct InstallOptions {
    pub slot: Option<String>,
    pub git: crate::app::git::GitInstallOptions,
    pub prompt: PromptBehavior,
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
        let (prefix, _package_name) = parse_cross_package_prefix(package);

        if let Some(pkg_type) = prefix {
            match pkg_type {
                "tar" | "tarball" => {
                    // Route to independent tar module
                    if crate::infra::debug::is_enabled() {
                        crate::infra::debug::log(
                            "workflow.install",
                            &format!("dispatch_tar package={}", package),
                        );
                    }

                    let tar_result = crate::app::tar::install(
                        config,
                        history,
                        package,
                        slot.as_deref(),
                        prompt_behavior,
                    )
                    .await;

                    match tar_result {
                        Ok(_) => {
                            tracing::info!("Successfully installed tar package: {}", package);
                            continue;
                        }
                        Err(e) => {
                            if !matches!(e, IiError::AbortedByUser) {
                                tracing::error!(
                                    "Failed to install tar package: {} - {}",
                                    package,
                                    e
                                );
                            }
                            failed_packages.push((package.clone(), "tar package".to_string()));
                            continue;
                        }
                    }
                }
                "git" => {
                    // Git packages go through cross module (which handles git)
                    let install_result = crate::app::cross::install_cross_package_direct(
                        config,
                        history,
                        package,
                        pkg_type,
                        &repository_service,
                        crate::app::cross::DirectInstallOptions {
                            git_options: &git_options,
                            slot: slot.as_deref(),
                            prompt_behavior,
                            component: git_options.component.as_deref(),
                            link_all: git_options.link_all,
                            create_desktop: git_options.create_desktop,
                        },
                    )
                    .await;

                    match install_result {
                        Ok(_) => {
                            tracing::info!("Successfully installed git package: {}", package);
                            continue;
                        }
                        Err(e) => {
                            if !matches!(e, IiError::AbortedByUser) {
                                tracing::error!(
                                    "Failed to install git package: {} - {}",
                                    package,
                                    e
                                );
                            }
                            failed_packages.push((package.clone(), "git package".to_string()));
                            continue;
                        }
                    }
                }
                "deb" | "rpm" | "zst" => {
                    // Route to cross module
                    if crate::infra::debug::is_enabled() {
                        crate::infra::debug::log(
                            "workflow.install",
                            &format!(
                                "dispatch_cross_direct package={} type={}",
                                package, pkg_type
                            ),
                        );
                    }

                    let install_result = crate::app::cross::install_cross_package_direct(
                        config,
                        history,
                        package,
                        pkg_type,
                        &repository_service,
                        crate::app::cross::DirectInstallOptions {
                            git_options: &git_options,
                            slot: slot.as_deref(),
                            prompt_behavior,
                            component: git_options.component.as_deref(),
                            link_all: git_options.link_all,
                            create_desktop: git_options.create_desktop,
                        },
                    )
                    .await;

                    match install_result {
                        Ok(_) => {
                            tracing::info!("Successfully installed cross package: {}", package);
                            continue;
                        }
                        Err(e) => {
                            if !matches!(e, IiError::AbortedByUser) {
                                tracing::error!(
                                    "Failed to install cross package: {} - {}",
                                    package,
                                    e
                                );
                            }
                            failed_packages.push((package.clone(), "cross package".to_string()));
                            continue;
                        }
                    }
                }
                _ => {
                    failed_packages.push((package.clone(), "unknown package type".to_string()));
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
            let appimage_source =
                crate::core::models::package::PackageType::extract_package_name(package);
            package_name = crate::app::appimage::infer_package_name(appimage_source);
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
                crate::app::cross::cross_spinner_options(config),
            )
        } else {
            Spinner::start_with_options(
                format!("Preparing installation for '{}'", package_name),
                config.spinner_options(),
            )
        };

        // Check for conflicts (only for packages that support slots)
        if source.supports_slots() {
            match slot_manager.determine_slot(&package_name, &source, slot.as_deref()) {
                Ok(determined_slot) => {
                    slot_name = determined_slot;
                }
                Err(e) => {
                    spinner.clear();
                    // Don't log error for user interrupts (Ctrl+C)
                    if !matches!(e, IiError::AbortedByUser) {
                        tracing::error!("{}", e);
                    }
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
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!("Failed to install {}: {}", package, e);
                        }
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
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!("Failed to install Flatpak {}: {}", package, e);
                        }
                        failed_packages.push((package.clone(), "Flatpak".to_string()));
                        spinner.fail(format!("Failed to install '{}'", package));
                    }
                }
            }
            PackageType::AppImage => {
                use crate::cli::output::Output;

                spinner.set_message("Installing AppImage...");
                let appimage_source =
                    crate::core::models::package::PackageType::extract_package_name(package);
                let system_mode = context.mode == InstallMode::System;

                // Check for existing installation (reinstall/downgrade)
                let existing_package = history.get_package(&package_name);
                if let Ok(Some(ref existing)) = existing_package {
                    if existing.slot == slot_name
                        || existing.slot == "default" && slot_name == "default"
                    {
                        // Can't easily get version from AppImage before download, so skip version check
                        // Just warn about reinstall
                        Output::new().warning(format!(
                            "{} is already installed -- reinstalling",
                            package_name
                        ));
                    }
                }

                let appimage_handler = crate::app::appimage::AppImageHandler::new(
                    config,
                    system_mode,
                    config.dry_run(),
                );

                match appimage_handler
                    .install(appimage_source, &package_name, Some(&slot_name))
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
                                    .unwrap_or_else(|| appimage_source.to_string()),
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
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!("Failed to install AppImage {}: {}", package_name, e);
                        }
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
                            PackageSource::Tar,
                            Some(&slot_name),
                            None,
                            Some(OperationDetails::tar(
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
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!("Failed to install tarball {}: {}", package, e);
                        }
                        failed_packages.push((package.clone(), "tarball".to_string()));
                        spinner.fail(format!("Failed to install '{}'", package));
                    }
                }
            }
            PackageType::CrossDistro => {
                // Cross-install handles its own spinners, so clear ours
                spinner.clear();
                match crate::app::cross::install_cross_packages(
                    config,
                    history,
                    std::slice::from_ref(package),
                    &repository_service,
                    prompt_behavior,
                    false,
                )
                .await
                {
                    Ok(_) => {
                        // Success message is already shown by cross install
                    }
                    Err(e) => {
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!(
                                "Failed to install cross-distro package {}: {}",
                                package_name,
                                e
                            );
                        }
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
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!("Failed to install .deb file {}: {}", package, e);
                        }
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
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!("Failed to install .rpm file {}: {}", package, e);
                        }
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

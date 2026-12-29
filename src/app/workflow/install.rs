//! Install workflow orchestration

use crate::app::common::slots::SlotManager;
use crate::app::git::{parse_git_target, GitReleaseClient, GitTarget};
use crate::backends::native::detect::Distro;
use crate::backends::native::PackageManagerExecutor;
use crate::backends::tarball::TarballHandler;
use crate::cli::output::Output;
use crate::cli::prompts::{self, Prompt, PromptBehavior};
use crate::cli::render::non_native::{
    phase, print_batch_tally, print_install_operation, print_install_result, InstallOperation,
    OpPhase,
};
use crate::config::{Config, RepoConfig, RepoType};
use crate::core::dal::repository::RepositoryManager;
use crate::core::errors::{IiError, Result};
use crate::core::history::{compare_versions, Action, History, OperationDetails, VersionCompare};
use crate::core::models::install_mode::InstallContext;
use crate::core::models::package::{InstallMode, PackageType};
use crate::core::models::Repository;
use crate::core::repository_service::RepositoryService;
use crate::core::source::PackageSource;
use std::sync::{Arc, Mutex};

use crate::infra::progress::Spinner;

use super::{detect_package_source, is_running_as_root, parse_cross_package_prefix};

#[derive(Debug, Clone, Default)]
pub struct InstallOptions {
    pub slot: Option<String>,
    pub git: crate::app::git::GitInstallOptions,
    pub prompt: PromptBehavior,
    /// Override package name (for url: installs)
    pub name: Option<String>,
}

fn parse_package_slot(spec: &str) -> (&str, Option<&str>) {
    if let Some((package_name, slot_name)) = spec.split_once('@') {
        (package_name, Some(slot_name))
    } else {
        (spec, None)
    }
}

fn find_installed_package_for_slot(
    history: &History,
    package_name: &str,
    slot_name: &str,
    source_candidates: &[&str],
) -> Result<Option<(String, String)>> {
    use crate::core::dal::PackageRepository;

    let pkg_repo = PackageRepository::new(&history.db);
    let packages = pkg_repo.list_packages(None, None, Some(package_name), None)?;

    for pkg in packages {
        if pkg.slot == slot_name {
            // Compare source_type strings
            let st = pkg.source_type.to_string();
            if source_candidates
                .iter()
                .any(|candidate| st.eq_ignore_ascii_case(candidate))
            {
                return Ok(Some((pkg.version, st)));
            }
        }
    }

    Ok(None)
}

async fn resolve_git_release_version(
    target: &GitTarget,
    git_options: &crate::app::git::GitInstallOptions,
) -> Result<String> {
    let client = GitReleaseClient::new()?;
    let release = if let Some(ref version) = git_options.version {
        client.fetch_version(target, version).await?
    } else {
        client.fetch_latest(target, git_options.prerelease).await?
    };
    Ok(release.version)
}

fn tar_repo_to_config(repo: &Repository) -> Result<RepoConfig> {
    if repo.repo_type != "tarball" {
        return Err(IiError::InvalidOperation(format!(
            "Not a tarball repository: {}",
            repo.repo_type
        )));
    }

    let archive_type = "tar.gz".to_string();
    let install_path = "/opt".to_string();

    Ok(RepoConfig {
        name: repo.name.clone(),
        url: repo.url.clone(),
        repo_type: RepoType::Tarball {
            archive_type,
            install_path,
        },
        enabled: repo.enabled,
        allow_unsigned: repo.allow_unsigned,
    })
}

async fn resolve_tar_target_version(
    history: &History,
    package_name: &str,
) -> Result<Option<String>> {
    let repo_mgr = RepositoryManager::new(&history.db);
    let repos = repo_mgr.list_enabled_repositories()?;
    if repos.is_empty() {
        return Ok(None);
    }

    let tarball_handler = TarballHandler;
    for repo in repos {
        if repo.repo_type != "tarball" {
            continue;
        }

        let repo_config = match tar_repo_to_config(&repo) {
            Ok(config) => config,
            Err(_) => continue,
        };

        match tarball_handler
            .find_package(&repo_config, &repo.name, package_name)
            .await
        {
            Ok(Some(info)) => return Ok(Some(info.version)),
            Ok(None) => continue,
            Err(_) => continue,
        }
    }

    Ok(None)
}

fn print_reinstall_or_downgrade_warning(
    out: &Output,
    package_name: &str,
    installed_version: &str,
    target_version: &str,
) {
    match compare_versions(installed_version, target_version) {
        VersionCompare::Equal => {
            out.warning(format!(
                "{}-{} is up to date -- reinstalling",
                package_name, installed_version
            ));
        }
        VersionCompare::Lesser => {
            out.warning(format!(
                "downgrading {} from {} to {}",
                package_name, installed_version, target_version
            ));
        }
        VersionCompare::Greater => {
            // Upgrade path: no warning.
        }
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
    if config.dry_run() {
        let out = Output::new();
        for package in &packages {
            out.info(format!("Would install {package}"));
        }
        return Ok(());
    }
    let slot = options.slot;
    let git_options = options.git;
    let prompt_behavior = options.prompt;
    let is_root = is_running_as_root();
    // Propagate ii -y / --no-confirm into native PM flags (dnf -y, pacman --noconfirm, …)
    let pm = pm.with_auto_yes(prompt_behavior.auto_yes || prompt_behavior.no_confirm);

    // Pre-flight package policy (blocklist): fail before any mutation
    if !config.policy.is_empty() {
        let specs: Vec<&str> = packages.iter().map(|s| s.as_str()).collect();
        config.policy.check_plan(&specs, &[])?;
    }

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
    let db_conn = crate::core::db::open(&config.db_path)?;
    let db_arc = Arc::new(Mutex::new(db_conn));
    let repository_service = RepositoryService::new(Arc::clone(&db_arc));

    // Create slot manager for slot handling (use separate connection)
    let slot_db_conn = crate::core::db::open(&config.db_path)?;
    let slot_manager = SlotManager::new(slot_db_conn);

    let distro = Distro::detect()?;
    let _can_build = matches!(distro, Distro::Arch | Distro::Manjaro | Distro::EndeavourOS);

    let out = Output::new();

    // Partition packages: native packages are batched into a single native PM
    // invocation; everything else is processed individually by ii.
    let mut native_packages: Vec<String> = Vec::new();
    let mut non_native_packages: Vec<&String> = Vec::new();

    for package in &packages {
        let (prefix, _) = parse_cross_package_prefix(package);
        if prefix.is_some() {
            non_native_packages.push(package);
            continue;
        }
        match PackageType::detect(package) {
            Ok(PackageType::Native) => native_packages.push(package.clone()),
            _ => non_native_packages.push(package),
        }
    }

    let has_non_native = !non_native_packages.is_empty();

    tracing::info!("Installing {} package(s)", packages.len());
    if has_non_native {
        out.section_header(&format!("Installing {} package(s)", packages.len()));
    }

    // Pre-confirmation reinstall warnings (only relevant for cross/git packages).
    for package in &packages {
        let (prefix, package_spec) = parse_cross_package_prefix(package);
        match prefix {
            Some("tar") | Some("tarball") => {
                let (package_name, slot_from_spec) = parse_package_slot(package_spec);
                let slot_name = slot.as_deref().or(slot_from_spec).unwrap_or("default");
                if let Some((installed_version, _source)) = find_installed_package_for_slot(
                    history,
                    package_name,
                    slot_name,
                    &["tar", "tarball", "cross-tar"],
                )? {
                    match resolve_tar_target_version(history, package_name).await {
                        Ok(Some(target_version)) => {
                            print_reinstall_or_downgrade_warning(
                                &out,
                                package_name,
                                &installed_version,
                                &target_version,
                            );
                        }
                        Ok(None) => {
                            out.warning(format!(
                                "{}-{} is already installed -- reinstalling",
                                package_name, installed_version
                            ));
                        }
                        Err(e) => {
                            tracing::debug!(
                                "Could not resolve tar target version for '{}': {}",
                                package_name,
                                e
                            );
                            out.warning(format!(
                                "{}-{} is already installed -- reinstalling",
                                package_name, installed_version
                            ));
                        }
                    }
                }
            }
            Some("git") => {
                let slot_name = slot.as_deref().unwrap_or("default");
                let target = match parse_git_target(package) {
                    Ok(target) => target,
                    Err(e) => {
                        tracing::debug!(
                            "Skipping pre-confirm git reinstall warning for '{}': {}",
                            package,
                            e
                        );
                        continue;
                    }
                };
                let package_name = target
                    .project_path
                    .split('/')
                    .next_back()
                    .unwrap_or(&target.project_path)
                    .to_string();
                if let Some((installed_version, _source)) = find_installed_package_for_slot(
                    history,
                    &package_name,
                    slot_name,
                    &["git-github", "git-gitlab"],
                )? {
                    match resolve_git_release_version(&target, &git_options).await {
                        Ok(target_version) => {
                            print_reinstall_or_downgrade_warning(
                                &out,
                                &package_name,
                                &installed_version,
                                &target_version,
                            );
                        }
                        Err(e) => {
                            tracing::debug!(
                                "Could not resolve git release version for '{}': {}",
                                package,
                                e
                            );
                            out.warning(format!(
                                "{}-{} is already installed -- reinstalling",
                                package_name, installed_version
                            ));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // ii confirmation is only needed for non-native packages.
    // For native-only installs the native PM handles its own prompts.
    if has_non_native
        && !prompts::confirm_install(
            &packages,
            prompt_behavior.auto_yes,
            prompt_behavior.no_confirm,
        )?
    {
        tracing::warn!("Installation cancelled by user.");
        out.warning("Installation cancelled by user.");
        return Ok(());
    }

    let mut failed_packages: Vec<(String, String)> = Vec::new();

    // Batch-install all native packages in a single native PM command.
    if !native_packages.is_empty() {
        if !is_root {
            return Err(IiError::PrivilegeError(
                "Native package installation requires root privileges.".to_string(),
            ));
        }

        match pm.install(&native_packages).await {
            Ok(_) => {
                for pkg in &native_packages {
                    if let Err(e) = history.record_install_native(pkg, None, None) {
                        tracing::error!("Failed to record installation of {}: {}", pkg, e);
                    }
                }
                tracing::info!("Installed {} native package(s)", native_packages.len());
                // Never auto-start services; only surface enable/start guidance when needed
                crate::app::common::service_detect::notify_services_for_packages(
                    &native_packages,
                    None,
                    prompt_behavior,
                    &out,
                );
            }
            Err(e) => return Err(e),
        }
    }

    // Process non-native packages individually through ii's type-dispatch.
    let non_native_total = non_native_packages.len();
    for (index, package) in non_native_packages.into_iter().enumerate() {
        out.normal(non_native_install_status(
            index + 1,
            non_native_total,
            package,
        ));
        // Check for cross package prefixes (tar:, deb:, rpm:)
        let (prefix, _package_name) = parse_cross_package_prefix(package);

        if let Some(pkg_type) = prefix {
            tracing::info!("Dispatching package: {} with type: {}", package, pkg_type);
            match pkg_type {
                "lang" => {
                    let mut target = crate::app::language::workflow::parse(package)?;
                    target.system = config.mode == crate::config::ConfigMode::System;
                    if slot.is_some() {
                        target.slot = slot.clone();
                    }
                    crate::app::language::workflow::install(
                        config,
                        history,
                        target,
                        prompt_behavior,
                    )
                    .await?;
                    continue;
                }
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
                        git_options.create_desktop,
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
                            failed_packages.push((package.clone(), format!("tar package: {e}")));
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
                            failed_packages.push((package.clone(), format!("git package: {e}")));
                            continue;
                        }
                    }
                }
                "url" => {
                    // Route to url install module
                    if crate::infra::debug::is_enabled() {
                        crate::infra::debug::log(
                            "workflow.install",
                            &format!("dispatch_url package={}", package),
                        );
                    }

                    let url_result = crate::app::url::install(
                        config,
                        history,
                        package,
                        slot.as_deref(),
                        prompt_behavior,
                        git_options.create_desktop,
                        options.name.as_deref(),
                    )
                    .await;

                    match url_result {
                        Ok(_) => {
                            tracing::info!("Successfully installed url package: {}", package);
                            continue;
                        }
                        Err(e) => {
                            if !matches!(e, IiError::AbortedByUser) {
                                tracing::error!(
                                    "Failed to install url package: {} - {}",
                                    package,
                                    e
                                );
                            }
                            failed_packages.push((package.clone(), format!("url package: {e}")));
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
                            // Service / desktop / sandbox hooks run inside the
                            // cross install path (including Arch DEB/RPM convert).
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
                            failed_packages.push((package.clone(), format!("cross package: {e}")));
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
                .ask_behavior(prompt_behavior)?;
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
                // Native packages are batch-installed above; reaching here
                // indicates a partitioning invariant violation.
                tracing::error!("Native package '{}' bypassed batch handler", package);
                failed_packages.push((package.clone(), "internal: bypassed batch".to_string()));
            }
            PackageType::Flatpak => {
                let user_mode = context.mode == InstallMode::User;
                spinner.clear();
                let mode = if user_mode { "user" } else { "system" };
                print_install_operation(
                    &out,
                    &InstallOperation::new("flatpak", package)
                        .source("flathub")
                        .mode(mode)
                        .dry_run(config.dry_run()),
                );
                phase(&out, OpPhase::Downloading, Some("via flatpak"));
                match ctx_pm.install_flatpak(package, user_mode).await {
                    Ok(_) => {
                        phase(&out, OpPhase::Recording, None);
                        history.record_install_flatpak(
                            package,
                            None,
                            Some(OperationDetails::flatpak("flathub", "stable")),
                        )?;
                        tracing::info!("Successfully installed Flatpak package {}", package);
                        print_install_result(&out, package, None, Some("flatpak"));
                    }
                    Err(e) => {
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!("Failed to install Flatpak {}: {}", package, e);
                        }
                        failed_packages.push((package.clone(), format!("Flatpak: {e}")));
                        out.error(format!("Failed to install '{}': {}", package, e));
                    }
                }
            }
            PackageType::AppImage => {
                spinner.clear();
                let appimage_source =
                    crate::core::models::package::PackageType::extract_package_name(package);
                let system_mode = context.mode == InstallMode::System;
                let mode = if system_mode { "system" } else { "user" };

                // Check for existing installation (reinstall/downgrade)
                let existing_package = history.get_package(&package_name);
                if let Ok(Some(ref existing)) = existing_package {
                    if existing.slot == slot_name
                        || existing.slot == "default" && slot_name == "default"
                    {
                        // Can't easily get version from AppImage before download, so skip version check
                        // Just warn about reinstall
                        out.warning(format!(
                            "{} is already installed -- reinstalling",
                            package_name
                        ));
                    }
                }

                print_install_operation(
                    &out,
                    &InstallOperation::new("appimage", &package_name)
                        .source(appimage_source)
                        .slot(&slot_name)
                        .target(context.install_path.clone())
                        .mode(mode)
                        .dry_run(config.dry_run()),
                );
                phase(&out, OpPhase::Downloading, None);

                let appimage_handler = crate::app::appimage::AppImageHandler::new(
                    config,
                    system_mode,
                    config.dry_run(),
                )
                .with_create_desktop(git_options.create_desktop);

                match appimage_handler
                    .install(appimage_source, &package_name, Some(&slot_name))
                    .await
                {
                    Ok(install_result) => {
                        phase(&out, OpPhase::Recording, None);
                        let _row_id = history.record_package(
                            "appimage",
                            &install_result.package_name,
                            &install_result.version,
                            if system_mode { "system" } else { "user" },
                            Some(&install_result.install_path),
                            Some(&install_result.launcher_path),
                            Some(&install_result.desktop_entry_path),
                            "appimage",
                            &slot_name,
                        )?;

                        let operation = history.record_install_appimage(
                            &install_result.package_name,
                            Some(install_result.slot.as_str()),
                            Some(&install_result.version),
                            Some(OperationDetails::appimage(
                                install_result
                                    .source_url
                                    .clone()
                                    .unwrap_or_else(|| appimage_source.to_string()),
                                install_result.asset_url.clone(),
                                Some(install_result.install_path.clone()),
                                Some(install_result.launcher_path.clone()),
                                Some(install_result.desktop_entry_path.clone()),
                            )),
                        )?;
                        if let Some(evidence) = &install_result.provenance {
                            history.record_verification(operation, evidence)?;
                        }

                        tracing::info!(
                            "Successfully installed AppImage {} (slot: {})",
                            install_result.package_name,
                            slot_name
                        );
                        print_install_result(
                            &out,
                            &install_result.package_name,
                            Some(&install_result.version),
                            Some("appimage"),
                        );
                    }
                    Err(e) => {
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!("Failed to install AppImage {}: {}", package_name, e);
                        }
                        failed_packages.push((package.clone(), format!("AppImage: {e}")));
                        out.error(format!("Failed to install '{}': {}", package_name, e));
                    }
                }
            }
            PackageType::Tarball => {
                spinner.set_message("Installing tarball...");
                match ctx_pm.install_tarball(package, &context.install_path).await {
                    Ok(provenance) => {
                        let operation = history.record_install_cross(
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
                        if let Some(evidence) = &provenance {
                            history.record_verification(operation, evidence)?;
                        }
                        // Also record in installed_packages so the package is
                        // visible to `i list`, `ii update`, `ii remove`, etc.
                        history.record_package(
                            "",
                            &package_name,
                            "0.0.0", // version not resolved in this path
                            if is_root { "system" } else { "user" },
                            Some(&context.install_path),
                            None, // launcher_path
                            None, // desktop_entry_path
                            "tar",
                            &slot_name,
                        )?;
                        tracing::info!("Successfully installed tarball {}", package);
                        spinner.success(format!("Installed '{}'", package));
                    }
                    Err(e) => {
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!("Failed to install tarball {}: {}", package, e);
                        }
                        failed_packages.push((package.clone(), format!("tarball: {e}")));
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
                        failed_packages.push((package.clone(), format!("cross-distro: {e}")));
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
                        crate::app::common::service_detect::notify_if_service_required(
                            package,
                            Some("deb"),
                            prompt_behavior,
                            &out,
                        );
                    }
                    Err(e) => {
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!("Failed to install .deb file {}: {}", package, e);
                        }
                        failed_packages.push((package.clone(), format!(".deb file: {e}")));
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
                        crate::app::common::service_detect::notify_if_service_required(
                            package,
                            Some("rpm"),
                            prompt_behavior,
                            &out,
                        );
                    }
                    Err(e) => {
                        // Don't log error for user interrupts (Ctrl+C)
                        if !matches!(e, IiError::AbortedByUser) {
                            tracing::error!("Failed to install .rpm file {}: {}", package, e);
                        }
                        failed_packages.push((package.clone(), format!(".rpm file: {e}")));
                        spinner.fail(format!("Failed to install '{}'", package));
                    }
                }
            }
        }
    }

    // Summary: only for non-native installs where ii managed the UX.
    // For native-only installs the PM already presented its own output.
    if has_non_native {
        let failed = failed_packages.len();
        let success = packages.len().saturating_sub(failed);
        tracing::info!(
            "Successfully installed {} package(s) (failed {})",
            success,
            failed
        );
        print_batch_tally(&out, "Installed", success, packages.len(), failed);
    }

    if !failed_packages.is_empty() {
        let error_msg = failed_packages
            .iter()
            .map(|(pkg, msg)| format!("{} ({})", pkg, msg))
            .collect::<Vec<_>>()
            .join(", ");
        tracing::error!("{}", error_msg);
        // Return a semantically correct error so the reporter can surface the
        // failed package names and per-package reasons. Do not overload
        // PackageNotFoundInRepo (its repo field is a repository name, not a
        // failure summary) because that hides the detail and misclassifies
        // failures as not-found lookups.
        return Err(IiError::PackageOperationFailed(format!(
            "Failed to install: {error_msg}"
        )));
    }

    if packages.iter().any(|package| needs_shell_setup(package)) {
        crate::cli::shell_setup::offer(config, prompt_behavior);
    }
    Ok(())
}

fn needs_shell_setup(package: &str) -> bool {
    match parse_cross_package_prefix(package).0 {
        Some("lang" | "tar" | "git" | "url") => true,
        Some(_) => false,
        None => matches!(
            PackageType::detect(package),
            Ok(PackageType::AppImage | PackageType::Tarball)
        ),
    }
}

fn non_native_install_status(index: usize, total: usize, package: &str) -> String {
    format!("Installing package {} of {}: {}", index, total, package)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_setup_only_for_ii_managed_paths() {
        for package in [
            "lang:go",
            "tar:tool",
            "git:owner/repo",
            "url:https://example.com/tool",
            "appimage:example",
            "tool.tar.gz",
        ] {
            assert!(needs_shell_setup(package), "{package}");
        }
        for package in [
            "vim",
            "flatpak:org.example.App",
            "fpk:org.example.App",
            "deb:tool",
            "tool.rpm",
        ] {
            assert!(!needs_shell_setup(package), "{package}");
        }
    }

    #[test]
    fn parse_package_slot_splits_name_and_slot() {
        let (name, slot) = parse_package_slot("bat@nightly");
        assert_eq!(name, "bat");
        assert_eq!(slot, Some("nightly"));
    }

    #[test]
    fn parse_package_slot_without_at_returns_none() {
        let (name, slot) = parse_package_slot("htop");
        assert_eq!(name, "htop");
        assert_eq!(slot, None);
    }

    #[test]
    fn tar_repo_to_config_rejects_non_tarball() {
        let repo = Repository {
            id: 1,
            name: "x".to_string(),
            url: "https://example.com".to_string(),
            repo_type: "deb".to_string(),
            enabled: true,
            priority: 0,
            gpg_key_id: None,
            added_at: crate::core::time::Timestamp::now(),
            last_refreshed_at: None,
            last_refresh_status: None,
            config_path: None,
            last_synced_at: None,
            sync_status: "ok".to_string(),
            distro: None,
            suite: None,
            allow_unsigned: false,
            extra: Default::default(),
        };
        assert!(tar_repo_to_config(&repo).is_err());
    }

    #[test]
    fn tar_repo_to_config_maps_tarball() {
        let repo = Repository {
            id: 1,
            name: "tb".to_string(),
            url: "https://example.com/repo".to_string(),
            repo_type: "tarball".to_string(),
            enabled: true,
            priority: 0,
            gpg_key_id: None,
            added_at: crate::core::time::Timestamp::now(),
            last_refreshed_at: None,
            last_refresh_status: None,
            config_path: None,
            last_synced_at: None,
            sync_status: "ok".to_string(),
            distro: None,
            suite: None,
            allow_unsigned: false,
            extra: Default::default(),
        };
        let cfg = tar_repo_to_config(&repo).unwrap();
        assert_eq!(cfg.name, "tb");
        assert!(matches!(cfg.repo_type, RepoType::Tarball { .. }));
    }

    #[test]
    fn non_native_install_status_formats_progress() {
        let s = non_native_install_status(2, 5, "vim");
        assert_eq!(s, "Installing package 2 of 5: vim");
    }
}

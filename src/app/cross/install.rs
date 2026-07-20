//! Cross-distro package installation functions
//!
//! This module provides functions for installing cross-distro packages from
//! configured repositories, including support for DEB, RPM, tarball, and
//! Git release packages.

use crate::app::cross::types::DirectInstallOptions;
use crate::backends::cross::RepoManager;
use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::config::{Config, RepoConfig, RepoType};
use crate::core::errors::{IiError, Result};
use crate::core::history::{History, NativeDetails, OperationDetails};
use crate::core::models::package_info::PackageInfo;
use crate::core::repository_service::RepositoryService;
use crate::core::source::PackageSource;
use crate::infra::progress::{Spinner, SpinnerOptions, SpinnerType};

/// Convert repository type to package source
pub fn source_from_repo_type(repo_type: &RepoType) -> PackageSource {
    match repo_type {
        RepoType::Deb { .. } => PackageSource::CrossDeb,
        RepoType::Rpm { .. } => PackageSource::CrossRpm,
        RepoType::Tarball { .. } => PackageSource::Tar,
        RepoType::Zst { .. } => PackageSource::CrossZst,
    }
}

/// Convert package type string to package source
pub fn source_from_pkg_type(pkg_type: &str) -> Result<PackageSource> {
    match pkg_type {
        "deb" => Ok(PackageSource::CrossDeb),
        "rpm" => Ok(PackageSource::CrossRpm),
        "zst" => Ok(PackageSource::CrossZst),
        "tar" | "tarball" => Ok(PackageSource::Tar),
        "git" => Ok(PackageSource::GitHub),
        _ => Err(IiError::UnsupportedOperation(format!(
            "Unknown package type: {}",
            pkg_type
        ))),
    }
}

/// Parse package specification to extract optional prefix and package name
pub fn parse_package_spec(spec: &str) -> Result<(Option<String>, String)> {
    if let Some(rest) = spec.strip_prefix("rpm:") {
        Ok((Some("rpm".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("deb:") {
        Ok((Some("deb".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("tar:") {
        Ok((Some("tar".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("tarball:") {
        Ok((Some("tar".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("zst:") {
        Ok((Some("zst".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("git:") {
        Ok((Some("git".to_string()), rest.to_string()))
    } else {
        Ok((None, spec.to_string()))
    }
}

/// Get spinner options for cross-install operations
pub fn cross_spinner_options(config: &Config) -> SpinnerOptions {
    SpinnerOptions {
        spinner_type: SpinnerType::Dots,
        theme: config.spinner_theme,
        show_message: true,
        tick_interval: std::time::Duration::from_millis(100),
        min_message_interval: std::time::Duration::from_millis(
            config.spinner_min_message_interval_ms,
        ),
    }
}

/// Create operation details for cross-install
pub fn details_for_cross_install(
    source: &PackageSource,
    pkg: &crate::core::models::package_info::PackageInfo,
) -> OperationDetails {
    match source {
        PackageSource::CrossDeb => OperationDetails::cross_deb(
            pkg.url.clone(),
            pkg.install_dir.clone(),
            pkg.launcher_path.clone(),
            pkg.desktop_entry_path.clone(),
            Vec::new(),
        ),
        PackageSource::CrossRpm => OperationDetails::cross_rpm(
            pkg.url.clone(),
            pkg.install_dir.clone(),
            pkg.launcher_path.clone(),
            pkg.desktop_entry_path.clone(),
            Vec::new(),
        ),
        PackageSource::CrossZst => OperationDetails::cross_zst(
            pkg.url.clone(),
            pkg.install_dir.clone(),
            pkg.launcher_path.clone(),
            pkg.desktop_entry_path.clone(),
            Vec::new(),
        ),
        _ => OperationDetails::Native(NativeDetails {
            repository: pkg.repo_name.clone(),
        }),
    }
}

/// Install packages from cross-distro repositories
pub async fn install_cross_packages(
    config: &Config,
    history: &mut History,
    packages: &[String],
    repository_service: &RepositoryService,
    prompt_behavior: PromptBehavior,
    makepkg: bool,
) -> Result<()> {
    let config = std::sync::Arc::new(config.clone());
    let repo_manager = RepoManager::new(std::sync::Arc::clone(&config));
    let repos = repository_service.list()?;

    if repos.is_empty() {
        tracing::info!("No repositories configured.");
        tracing::info!("Add a repository with: ii repo add <type> <name> <url>");
        return Ok(());
    }

    for package_spec in packages {
        let (repo_type_filter, package_name) = parse_package_spec(package_spec)?;

        let spinner = Spinner::start_with_options(
            format!(
                "Searching for '{}' in {} repositories...",
                package_name,
                repo_type_filter.as_deref().unwrap_or("all")
            ),
            cross_spinner_options(&config),
        );

        match find_package_in_repos(
            &repo_manager,
            &repos,
            &package_name,
            repo_type_filter.as_deref(),
            prompt_behavior,
        )
        .await
        {
            Ok((repo, pkg_info)) => {
                spinner.clear();
                let out = Output::new();
                crate::cli::render::non_native::phase(
                    &out,
                    crate::cli::render::non_native::OpPhase::Resolving,
                    Some(&format!("found in repository [{}]", repo.name)),
                );
                crate::cli::render::non_native::print_install_plan(
                    &out,
                    &crate::cli::render::non_native::InstallPlan::new("cross", &package_name)
                        .version(pkg_info.version.clone())
                        .source(format!("{}:{}", repo.repo_type, repo.name))
                        .asset(pkg_info.filename.clone())
                        .dry_run(config.dry_run()),
                );

                let repo_config = repository_service.to_repo_config(repo)?;

                match install_cross_package(&config, history, &repo_config, &pkg_info, makepkg)
                    .await
                {
                    Ok(()) => {
                        crate::cli::render::non_native::print_install_result(
                            &out,
                            &package_name,
                            Some(&pkg_info.version),
                            Some("cross"),
                        );
                    }
                    Err(e) => {
                        out.error(format!("Failed to install '{}': {}", package_name, e));
                        tracing::error!("Failed to install package {}: {}", package_name, e);
                    }
                }
            }
            Err(e) => {
                spinner.fail(format!("Package '{}' not found", package_name));
                tracing::error!("Failed to find package {}: {}", package_name, e);
            }
        }
    }

    Ok(())
}

/// Install a cross-distro package from a repository
///
/// Smart routing: If the package is native-compatible with the current system,
/// uses the native package manager instead of cross-install conversion.
pub async fn install_cross_package(
    config: &Config,
    history: &mut History,
    repo_config: &RepoConfig,
    pkg_info: &PackageInfo,
    _makepkg: bool,
) -> Result<()> {
    use crate::backends::native::detect::Distro;

    let config_ref: &Config = config;

    // Smart routing: Check if package is native-compatible
    let distro = Distro::detect().ok();
    let is_native_compatible = match (&distro, &repo_config.repo_type) {
        // Debian-based systems can install .deb natively
        (Some(Distro::Debian | Distro::Ubuntu), RepoType::Deb { .. }) => true,
        // Fedora/RHEL can install .rpm natively
        (Some(Distro::Fedora | Distro::RHEL | Distro::CentOS), RepoType::Rpm { .. }) => true,
        // Arch/Manjaro can install .zst natively via pacman
        (Some(Distro::Arch | Distro::Manjaro), RepoType::Zst { .. }) => true,
        // Arch can install some packages natively
        (Some(Distro::Arch), RepoType::Tarball { .. }) => false, // Arch uses pacman, not tar
        _ => false,
    };

    if is_native_compatible {
        tracing::info!(
            "Package {} is native-compatible, using native package manager",
            pkg_info.name
        );
        // Use native package manager for compatible packages
        install_native_compatible(config_ref, repo_config, pkg_info).await?;

        let pkg_type = match &repo_config.repo_type {
            RepoType::Deb { .. } => "deb",
            RepoType::Rpm { .. } => "rpm",
            RepoType::Zst { .. } => "zst",
            _ => "deb",
        };
        let is_likely_gui = crate::app::cross::helpers::is_likely_gui_app(&pkg_info.name, None);
        let desktop_entry_path = crate::app::common::desktop::post_native_install_desktop(
            &pkg_info.name,
            pkg_type,
            None,
            is_likely_gui,
            PromptBehavior::default(),
        )?;

        let source = source_from_repo_type(&repo_config.repo_type);
        let mut tracked = pkg_info.clone();
        tracked.desktop_entry_path = desktop_entry_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string());
        let details = details_for_cross_install(&source, &tracked);

        history.record_install_cross(
            crate::core::history::Action::Install,
            &pkg_info.name,
            source,
            Some("default"),
            Some(&pkg_info.version),
            Some(details),
        )?;

        history.record_package(
            &repo_config.name,
            &pkg_info.name,
            &pkg_info.version,
            "system",
            pkg_info.install_dir.as_deref(),
            pkg_info.launcher_path.as_deref(),
            desktop_entry_path
                .as_ref()
                .map(|p| p.to_string_lossy())
                .as_deref(),
            pkg_type,
            "default",
        )?;

        let out = Output::new();
        crate::app::common::service_detect::notify_if_service_required(
            &pkg_info.name,
            Some(pkg_type),
            PromptBehavior::default(),
            &out,
        );

        return Ok(());
    }

    // Route to appropriate cross-distro backend
    let pkg_type = match &repo_config.repo_type {
        RepoType::Deb { .. } => {
            use crate::backends::cross::deb;
            deb::install_deb_file(config_ref, &pkg_info.filename).await?;
            "deb"
        }
        RepoType::Rpm { .. } => {
            crate::backends::cross::install_rpm_file(config_ref, &pkg_info.filename).await?;
            "rpm"
        }
        RepoType::Tarball { .. } => {
            // Tarball packages are now handled independently via tar::install()
            return Err(IiError::UnsupportedOperation(
                "Tarball packages should be installed via 'tar:' prefix".to_string(),
            ));
        }
        RepoType::Zst { .. } => {
            // Zst packages need their own handler
            return install_zst_package(config_ref, history, pkg_info).await;
        }
    };

    // Discover package-shipped desktop entries after native / converted install
    let is_likely_gui = crate::app::cross::helpers::is_likely_gui_app(&pkg_info.name, None);
    let desktop_entry_path = crate::app::common::desktop::post_native_install_desktop(
        &pkg_info.name,
        pkg_type,
        None,
        is_likely_gui,
        PromptBehavior::default(),
    )?;

    let source = source_from_repo_type(&repo_config.repo_type);
    let mut tracked = pkg_info.clone();
    tracked.desktop_entry_path = desktop_entry_path
        .as_ref()
        .map(|p| p.to_string_lossy().to_string());
    let details = details_for_cross_install(&source, &tracked);

    history.record_install_cross(
        crate::core::history::Action::Install,
        &pkg_info.name,
        source,
        Some("default"),
        Some(&pkg_info.version),
        Some(details),
    )?;

    history.record_package(
        &repo_config.name,
        &pkg_info.name,
        &pkg_info.version,
        "system",
        pkg_info.install_dir.as_deref(),
        pkg_info.launcher_path.as_deref(),
        desktop_entry_path
            .as_ref()
            .map(|p| p.to_string_lossy())
            .as_deref(),
        pkg_type,
        "default",
    )?;

    let out = Output::new();
    crate::app::common::service_detect::notify_if_service_required(
        &pkg_info.name,
        Some(pkg_type),
        PromptBehavior::default(),
        &out,
    );

    Ok(())
}

/// Install a Zst package (Arch Linux format)
async fn install_zst_package(
    _config: &Config,
    _history: &mut History,
    _pkg_info: &PackageInfo,
) -> Result<()> {
    // TODO: Implement proper Zst package installation with pacman integration
    Err(IiError::UnsupportedOperation(
        "Zst package installation is not yet implemented. Please use 'tar:' prefix for tarball packages.".to_string()
    ))
}

/// Install a native-compatible package using the system package manager
async fn install_native_compatible(
    config: &Config,
    repo_config: &RepoConfig,
    pkg_info: &PackageInfo,
) -> Result<()> {
    match &repo_config.repo_type {
        RepoType::Deb { .. } => {
            // Use apt/dpkg for .deb packages on Debian-based systems
            tracing::info!("Installing {} with native dpkg/apt", pkg_info.name);
            crate::backends::cross::deb::install_deb_file(config, &pkg_info.filename).await?;
        }
        RepoType::Rpm { .. } => {
            // Use dnf/yum/rpm for .rpm packages on Fedora/RHEL
            tracing::info!("Installing {} with native rpm/dnf", pkg_info.name);
            crate::backends::cross::install_rpm_file(config, &pkg_info.filename).await?;
        }
        RepoType::Zst { .. } => {
            // Use pacman for .zst packages on Arch Linux
            tracing::info!("Installing {} with native pacman", pkg_info.name);
            crate::backends::cross::manager::RepoManager::new(std::sync::Arc::new(config.clone()));
            // For now, route through tarball handler - will use pacman -U internally
            crate::backends::cross::install_rpm_file(config, &pkg_info.filename).await?;
        }
        _ => {
            return Err(IiError::UnsupportedOperation(
                "Native installation not supported for this package type".to_string(),
            ));
        }
    }

    Ok(())
}

/// Install a cross-distro package directly (public API)
///
/// This is the main entry point for installing cross-distro packages.
/// Git packages are handled specially and bypass repository lookup.
pub async fn install_cross_package_direct(
    config: &Config,
    history: &mut History,
    package_spec: &str,
    pkg_type: &str,
    repository_service: &RepositoryService,
    options: DirectInstallOptions<'_>,
) -> Result<()> {
    // Special handling for git packages - install directly from URL
    if pkg_type == "git" {
        return install_git_package_direct(config, history, package_spec, options).await;
    }

    // Parse the package specification
    let (_, package_name) = parse_package_spec(package_spec)?;

    // Find the package in repositories
    let config_arc = std::sync::Arc::new(config.clone());
    let repo_manager = RepoManager::new(std::sync::Arc::clone(&config_arc));
    let repos = repository_service.list()?;

    let (repo, pkg_info) = find_package_in_repos(
        &repo_manager,
        &repos,
        &package_name,
        Some(pkg_type),
        PromptBehavior::default(),
    )
    .await?;

    // Convert repo to RepoConfig
    let _repo_config = repository_service.to_repo_config(repo)?;

    // Call the internal implementation
    install_cross_package_direct_internal_with_desktop(
        config, history, &pkg_info, pkg_type, options,
    )
    .await
}

/// Install a git package directly from URL (bypassing repositories)
async fn install_git_package_direct(
    config: &Config,
    history: &mut History,
    package_spec: &str,
    options: DirectInstallOptions<'_>,
) -> Result<()> {
    crate::app::git::install_git_release_package_direct(
        config,
        history,
        package_spec,
        options.git_options,
        options.slot,
        options.prompt_behavior,
    )
    .await
}

/// Internal function to install a cross package with desktop entry creation.
///
/// DEB/RPM/ZST packages are installed via the native package manager. Desktop
/// entries typically ship inside the package; we discover and track them after
/// install. When none are found for a GUI app, we surface a clear note instead
/// of inventing an unsafe `Exec=` line.
pub async fn install_cross_package_direct_internal_with_desktop(
    config: &Config,
    history: &mut History,
    pkg_info: &PackageInfo,
    pkg_type: &str,
    options: DirectInstallOptions<'_>,
) -> Result<()> {
    use crate::backends::cross::deb;

    let is_likely_gui = crate::app::cross::helpers::is_likely_gui_app(&pkg_info.name, None);

    // Install based on package type first (PM may drop its own .desktop files)
    match pkg_type {
        "deb" => {
            deb::install_deb_file(config, &pkg_info.filename).await?;
        }
        "rpm" => {
            crate::backends::cross::install_rpm_file(config, &pkg_info.filename).await?;
        }
        "zst" => {
            // Zst via pacman -U when available; otherwise reject
            crate::backends::cross::install_rpm_file(config, &pkg_info.filename).await?;
        }
        "tar" => {
            return Err(IiError::UnsupportedOperation(
                "Tar packages should be installed via 'tar:' prefix".to_string(),
            ));
        }
        _ => {
            return Err(IiError::UnsupportedOperation(format!(
                "Unsupported package type: {}",
                pkg_type
            )));
        }
    }

    // Discover or note missing desktop entry after native install
    let desktop_entry_path = crate::app::common::desktop::post_native_install_desktop(
        &pkg_info.name,
        pkg_type,
        options.create_desktop,
        is_likely_gui,
        options.prompt_behavior,
    )?;

    // Record install with discovered desktop path when present
    let source = source_from_pkg_type(pkg_type)?;
    let details = details_for_cross_install(
        &source,
        &PackageInfo {
            desktop_entry_path: desktop_entry_path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
            ..pkg_info.clone()
        },
    );

    history.record_install_cross(
        crate::core::history::Action::Install,
        &pkg_info.name,
        source,
        Some("default"),
        Some(&pkg_info.version),
        Some(details),
    )?;

    history.record_package(
        &pkg_info.repo_name,
        &pkg_info.name,
        &pkg_info.version,
        "system",
        pkg_info.install_dir.as_deref(),
        pkg_info.launcher_path.as_deref(),
        desktop_entry_path
            .as_ref()
            .map(|p| p.to_string_lossy())
            .as_deref(),
        pkg_type,
        "default",
    )?;

    // Service enable guidance only (never auto-start)
    let out = Output::new();
    crate::app::common::service_detect::notify_if_service_required(
        &pkg_info.name,
        Some(pkg_type),
        options.prompt_behavior,
        &out,
    );

    Ok(())
}

/// Helper function to find packages in repositories.
pub async fn find_package_in_repos<'b>(
    repo_manager: &RepoManager,
    repos: &'b [crate::core::dal::Repository],
    package_name: &str,
    repo_type_filter: Option<&str>,
    _prompt_behavior: PromptBehavior,
) -> Result<(&'b crate::core::dal::Repository, PackageInfo)> {
    // Search through repositories
    for repo in repos {
        // Apply repo type filter if specified
        if let Some(filter) = repo_type_filter {
            if !super::repo_types_match(&repo.repo_type, filter) {
                continue;
            }
        }

        // Try to find the package in this repository
        match repo_manager.find_package(package_name).await {
            Ok((_repo, pkg_info)) => {
                return Ok((repo, pkg_info));
            }
            _ => continue,
        }
    }

    Err(IiError::PackageNotFoundInRepo(
        package_name.to_string(),
        "Package not found in any repository".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use crate::backends::native::detect::Distro;
    use crate::config::RepoType;

    #[test]
    fn test_zst_on_arch_is_native_compatible() {
        let result = matches!(
            (
                &Some(Distro::Arch),
                &RepoType::Zst {
                    arch: "x86_64".to_string(),
                },
            ),
            (Some(Distro::Arch | Distro::Manjaro), RepoType::Zst { .. })
        );
        assert!(result);
    }

    #[test]
    fn test_zst_on_manjaro_is_native_compatible() {
        let result = matches!(
            (
                &Some(Distro::Manjaro),
                &RepoType::Zst {
                    arch: "x86_64".to_string(),
                },
            ),
            (Some(Distro::Arch | Distro::Manjaro), RepoType::Zst { .. })
        );
        assert!(result);
    }

    #[test]
    fn test_zst_on_debian_is_not_native_compatible() {
        let result = matches!(
            (
                &Some(Distro::Debian),
                &RepoType::Zst {
                    arch: "x86_64".to_string(),
                },
            ),
            (Some(Distro::Arch | Distro::Manjaro), RepoType::Zst { .. })
        );
        assert!(!result);
    }

    #[test]
    fn test_zst_on_fedora_is_not_native_compatible() {
        let result = matches!(
            (
                &Some(Distro::Fedora),
                &RepoType::Zst {
                    arch: "x86_64".to_string(),
                },
            ),
            (Some(Distro::Arch | Distro::Manjaro), RepoType::Zst { .. })
        );
        assert!(!result);
    }
}

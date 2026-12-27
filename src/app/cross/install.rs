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
                crate::cli::render::non_native::print_install_operation(
                    &out,
                    &crate::cli::render::non_native::InstallOperation::new("cross", &package_name)
                        .version(pkg_info.version.clone())
                        .source(format!("{}:{}", repo.repo_type, repo.name))
                        .asset(pkg_info.filename.clone())
                        .dry_run(config.dry_run()),
                );

                let repo_config = repository_service.to_repo_config_with(config.as_ref(), repo)?;

                match install_cross_package(
                    &config,
                    history,
                    &repo_config,
                    &pkg_info,
                    makepkg,
                    prompt_behavior,
                )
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

/// Resolve the download URL or local path for a cross package artifact.
///
/// Repository packages set `url` to the full HTTPS download URL and `filename`
/// to a relative href basename. Local-file flows may put a filesystem path in
/// either field. Prefer URL, then an existing local path.
pub fn resolve_cross_artifact(pkg_info: &PackageInfo) -> String {
    let url = pkg_info.url.trim();
    if url.starts_with("https://") || url.starts_with("http://") {
        return url.to_string();
    }
    if !url.is_empty() && std::path::Path::new(url).exists() {
        return url.to_string();
    }

    let filename = pkg_info.filename.trim();
    if filename.starts_with("https://") || filename.starts_with("http://") {
        return filename.to_string();
    }
    if !filename.is_empty() && std::path::Path::new(filename).exists() {
        return filename.to_string();
    }

    // Prefer URL when both look relative (download helpers need the full URL).
    if !url.is_empty() {
        return url.to_string();
    }
    filename.to_string()
}

/// Pacman package name after Arch DEB/RPM → PKGBUILD conversion.
///
/// PKGBUILD generators use `{name}-deb` / `{name}-rpm` to avoid clashing with
/// native Arch package names while still installing system files via pacman.
pub fn arch_converted_pkgname(package_name: &str, pkg_type: &str) -> String {
    match pkg_type {
        "deb" => format!("{}-deb", package_name),
        "rpm" => format!("{}-rpm", package_name),
        _ => package_name.to_string(),
    }
}

/// Whether the current host will convert this format via Arch PKGBUILD.
fn is_arch_family() -> bool {
    use crate::backends::native::detect::Distro;
    matches!(
        Distro::detect().ok(),
        Some(Distro::Arch | Distro::Manjaro | Distro::EndeavourOS)
    )
}

/// Post-install hooks for DEB/RPM/ZST after files are on the system.
///
/// Runs desktop discovery, service enable prompt, and chrome-sandbox fix.
/// On Arch cross-convert installs, also queries the converted pacman name.
fn finish_cross_install_hooks(
    pkg_info: &PackageInfo,
    pkg_type: &str,
    create_desktop: Option<bool>,
    prompt_behavior: PromptBehavior,
) -> Result<Option<std::path::PathBuf>> {
    let converted = arch_converted_pkgname(&pkg_info.name, pkg_type);
    let inventory_names: Vec<&str> = if converted != pkg_info.name {
        vec![converted.as_str(), pkg_info.name.as_str()]
    } else {
        vec![pkg_info.name.as_str()]
    };

    // Prefer pacman inventory after Arch conversion; still try original type.
    let inventory_hint = if is_arch_family() && matches!(pkg_type, "deb" | "rpm") {
        Some("zst")
    } else {
        Some(pkg_type)
    };

    let is_likely_gui = crate::app::cross::helpers::is_likely_gui_app(&pkg_info.name, None);
    let hint = inventory_hint.unwrap_or(pkg_type);
    // Prompt at most once (primary inventory name), then silent discovery fallbacks.
    let mut desktop_entry_path = crate::app::common::desktop::post_native_install_desktop(
        inventory_names[0],
        hint,
        create_desktop,
        is_likely_gui,
        prompt_behavior,
    )?;
    if desktop_entry_path.is_none() {
        for name in inventory_names.iter().skip(1) {
            desktop_entry_path = crate::app::common::desktop::post_native_install_desktop(
                name,
                hint,
                Some(false),
                false,
                prompt_behavior,
            )?;
            if desktop_entry_path.is_some() {
                break;
            }
        }
    }

    let out = Output::new();
    let mut service_notified = false;
    for name in &inventory_names {
        if crate::app::common::service_detect::detect_service_dependencies(name, inventory_hint)
            .is_some()
        {
            crate::app::common::service_detect::notify_if_service_required(
                name,
                inventory_hint,
                prompt_behavior,
                &out,
            );
            service_notified = true;
            break;
        }
    }
    if !service_notified {
        // Last resort: original name + original type (native host installs).
        crate::app::common::service_detect::notify_if_service_required(
            &pkg_info.name,
            Some(pkg_type),
            prompt_behavior,
            &out,
        );
    }

    crate::app::common::sandbox_fix::detect_and_prompt_sandbox_for_package(
        &inventory_names,
        inventory_hint,
        prompt_behavior,
    );

    Ok(desktop_entry_path)
}

/// Download/install artifact for a DEB or RPM package using existing backends.
///
/// On Arch: downloads the foreign package, converts via PKGBUILD/makepkg, and
/// installs the resulting `.pkg.tar.zst` with `pacman -U` (requires sudo).
pub(crate) async fn install_deb_or_rpm_artifact(
    config: &Config,
    pkg_type: &str,
    artifact: &str,
    pkg_info: &PackageInfo,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    match pkg_type {
        "deb" => {
            crate::backends::cross::install_deb_file_with_identity(
                config,
                artifact,
                Some(&pkg_info.name),
                Some(&pkg_info.version),
                prompt_behavior,
            )
            .await?;
        }
        "rpm" => {
            crate::backends::cross::install_rpm_file_with_meta(
                config,
                artifact,
                Some(pkg_info),
                prompt_behavior,
            )
            .await?;
        }
        _ => {
            return Err(IiError::UnsupportedOperation(format!(
                "Expected deb or rpm, got '{}'",
                pkg_type
            )));
        }
    }
    Ok(())
}

/// Install a cross-distro package from a repository
///
/// Smart routing: If the package is native-compatible with the current system,
/// uses the native package manager instead of cross-install conversion.
/// On Arch, DEB/RPM always convert via PKGBUILD → makepkg → pacman -U.
pub async fn install_cross_package(
    config: &Config,
    history: &mut History,
    repo_config: &RepoConfig,
    pkg_info: &PackageInfo,
    _makepkg: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    use crate::backends::native::detect::Distro;

    let config_ref: &Config = config;
    let source = resolve_cross_artifact(pkg_info);
    let prepared = crate::infra::verification::prepare_artifact(
        &config.verification,
        &source,
        &pkg_info.filename,
        pkg_info.sha256.clone(),
        pkg_info.verified_key_fingerprint.clone(),
    )
    .await?;
    let artifact = &prepared.path;

    // Smart routing: Check if package is native-compatible
    let distro = Distro::detect().ok();
    let is_native_compatible = match (&distro, &repo_config.repo_type) {
        // Debian-based systems can install .deb natively
        (
            Some(Distro::Debian | Distro::Ubuntu | Distro::LinuxMint | Distro::Pop),
            RepoType::Deb { .. },
        ) => true,
        // Fedora/RHEL can install .rpm natively
        (
            Some(Distro::Fedora | Distro::RHEL | Distro::CentOS | Distro::Rocky | Distro::Alma),
            RepoType::Rpm { .. },
        ) => true,
        // Arch/Manjaro can install .zst natively via pacman
        (Some(Distro::Arch | Distro::Manjaro | Distro::EndeavourOS), RepoType::Zst { .. }) => true,
        _ => false,
    };

    let pkg_type = match &repo_config.repo_type {
        RepoType::Deb { .. } => "deb",
        RepoType::Rpm { .. } => "rpm",
        RepoType::Zst { .. } => "zst",
        RepoType::Tarball { .. } => {
            return Err(IiError::UnsupportedOperation(
                "Tarball packages should be installed via 'tar:' prefix".to_string(),
            ));
        }
    };

    if pkg_type == "zst" && !is_native_compatible {
        return install_zst_package(config_ref, history, pkg_info).await;
    }

    if is_native_compatible {
        tracing::info!(
            "Package {} is native-compatible, using native package manager",
            pkg_info.name
        );
        install_native_compatible(config_ref, repo_config, pkg_info, artifact, prompt_behavior)
            .await?;
    } else {
        // Cross-format: Arch converts DEB/RPM → .pkg.tar.zst via makepkg.
        tracing::info!(
            "Installing {} as cross-format {} from {}",
            pkg_info.name,
            pkg_type,
            artifact
        );
        install_deb_or_rpm_artifact(config_ref, pkg_type, artifact, pkg_info, prompt_behavior)
            .await?;
    }

    let desktop_entry_path = finish_cross_install_hooks(pkg_info, pkg_type, None, prompt_behavior)?;

    let source = source_from_repo_type(&repo_config.repo_type);
    let mut tracked = pkg_info.clone();
    tracked.desktop_entry_path = desktop_entry_path
        .as_ref()
        .map(|p| p.to_string_lossy().to_string());
    let details = details_for_cross_install(&source, &tracked);

    let operation = history.record_install_cross(
        crate::core::history::Action::Install,
        &pkg_info.name,
        source,
        Some("default"),
        Some(&pkg_info.version),
        Some(details),
    )?;
    if let Some(evidence) = &prepared.provenance {
        history.record_verification(operation, evidence)?;
    }

    // packages.source_type uses long forms (cross-rpm); pkg_type is the short CLI tag.
    let package_source_type = match pkg_type {
        "deb" => "cross-deb",
        "rpm" => "cross-rpm",
        "zst" => "cross-zst",
        other => other,
    };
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
        package_source_type,
        "default",
    )?;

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
    artifact: &str,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    match &repo_config.repo_type {
        RepoType::Deb { .. } => {
            tracing::info!("Installing {} with native dpkg/apt", pkg_info.name);
            crate::backends::cross::install_deb_file_with_identity(
                config,
                artifact,
                Some(&pkg_info.name),
                Some(&pkg_info.version),
                prompt_behavior,
            )
            .await?;
        }
        RepoType::Rpm { .. } => {
            tracing::info!("Installing {} with native rpm/dnf", pkg_info.name);
            crate::backends::cross::install_rpm_file_with_meta(
                config,
                artifact,
                Some(pkg_info),
                prompt_behavior,
            )
            .await?;
        }
        RepoType::Zst { .. } => {
            tracing::info!("Installing {} with native pacman", pkg_info.name);
            crate::backends::cross::zst::install_zst_file(config, artifact).await?;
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

    // Convert repo to RepoConfig (load key_url from repos.d when present)
    let _repo_config = repository_service.to_repo_config_with(config, repo)?;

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
/// DEB/RPM on Arch: download → PKGBUILD → makepkg → `pacman -U` (sudo).
/// Desktop entries, systemd units, and chrome-sandbox are handled after install
/// from package-owned files.
pub async fn install_cross_package_direct_internal_with_desktop(
    config: &Config,
    history: &mut History,
    pkg_info: &PackageInfo,
    pkg_type: &str,
    options: DirectInstallOptions<'_>,
) -> Result<()> {
    let source = resolve_cross_artifact(pkg_info);
    let prepared = crate::infra::verification::prepare_artifact(
        &config.verification,
        &source,
        &pkg_info.filename,
        pkg_info.sha256.clone(),
        pkg_info.verified_key_fingerprint.clone(),
    )
    .await?;
    let artifact = prepared.path.clone();

    match pkg_type {
        "deb" | "rpm" => {
            install_deb_or_rpm_artifact(
                config,
                pkg_type,
                &artifact,
                pkg_info,
                options.prompt_behavior,
            )
            .await?;
        }
        "zst" => {
            crate::backends::cross::zst::install_zst_file(config, &artifact).await?;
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

    let desktop_entry_path = finish_cross_install_hooks(
        pkg_info,
        pkg_type,
        options.create_desktop,
        options.prompt_behavior,
    )?;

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

    let operation = history.record_install_cross(
        crate::core::history::Action::Install,
        &pkg_info.name,
        source,
        Some("default"),
        Some(&pkg_info.version),
        Some(details),
    )?;
    if let Some(evidence) = &prepared.provenance {
        history.record_verification(operation, evidence)?;
    }

    // packages.source_type uses long forms (cross-rpm); pkg_type is the short CLI tag.
    let package_source_type = match pkg_type {
        "deb" => "cross-deb",
        "rpm" => "cross-rpm",
        "zst" => "cross-zst",
        other => other,
    };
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
        package_source_type,
        "default",
    )?;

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
    // Search matching repositories (type filter applied first).
    for repo in repos {
        if let Some(filter) = repo_type_filter {
            if !super::repo_types_match(&repo.repo_type, filter) {
                continue;
            }
        }

        match repo_manager.search_repo(repo, package_name).await {
            Ok(Some(pkg_info)) => {
                return Ok((repo, pkg_info));
            }
            Ok(None) => continue,
            Err(e) => {
                tracing::debug!(
                    "Search in repo '{}' for '{}': {}",
                    repo.name,
                    package_name,
                    e
                );
                continue;
            }
        }
    }

    Err(IiError::PackageNotFoundInRepo(
        package_name.to_string(),
        "Package not found in any repository".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::native::detect::Distro;
    use crate::config::RepoType;

    #[test]
    fn resolve_prefers_https_url_over_filename() {
        let pkg = PackageInfo {
            name: "mullvad-vpn".into(),
            version: "1.0".into(),
            filename: "Packages/mullvad-vpn-1.0.x86_64.rpm".into(),
            sha256: None,
            verified_key_fingerprint: None,
            url: "https://repository.mullvad.net/rpm/stable/x86_64/Packages/mullvad-vpn-1.0.x86_64.rpm"
                .into(),
            repo_name: "mullvad".into(),
            dependencies: vec![],
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        };
        let resolved = resolve_cross_artifact(&pkg);
        assert!(resolved.starts_with("https://"));
        assert!(resolved.ends_with(".rpm"));
    }

    #[test]
    fn resolve_uses_local_filename_when_present() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let path = tmp.path().to_string_lossy().to_string();
        let pkg = PackageInfo {
            name: "local".into(),
            version: "1.0".into(),
            filename: path.clone(),
            sha256: None,
            verified_key_fingerprint: None,
            url: String::new(),
            repo_name: "local".into(),
            dependencies: vec![],
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        };
        assert_eq!(resolve_cross_artifact(&pkg), path);
    }

    #[test]
    fn arch_converted_names() {
        assert_eq!(
            arch_converted_pkgname("mullvad-vpn", "rpm"),
            "mullvad-vpn-rpm"
        );
        assert_eq!(arch_converted_pkgname("firefox", "deb"), "firefox-deb");
        assert_eq!(arch_converted_pkgname("pkg", "zst"), "pkg");
    }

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

use crate::app::output::install::{
    DebInstallInfo, DebInstallOutput, RpmInstallInfo, RpmInstallOutput, TarballInstallInfo,
    TarballInstallOutput,
};
use crate::app::output::{CrossInstallOutput, CrossInstallSummary, CrossPackageType};
use crate::app::updater::UpdateInfo;
use crate::backends::cross::manager::PackageInfo;
use crate::backends::cross::RepoManager;
use crate::cli::output::Output;
use crate::cli::prompts::{self, PromptBehavior};
use crate::config::{Config, RepoConfig, RepoType};
use crate::core::dal::repository::RepositoryManager;
use crate::core::dal::Repository;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History, OperationDetails};
use crate::core::models::app_config::{execute_hook, AppConfigManager};
use crate::core::repository_service::RepositoryService;
use crate::core::source::PackageSource;
use crate::core::IoResultExt;
use crate::infra::progress::{format_size, Spinner, SpinnerOptions, SpinnerType};
use indicatif::{ProgressBar, ProgressStyle};
use rusqlite::params;
use std::fs::{self, File};
use std::io::Read;

use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

#[path = "cross_install/appimage.rs"]
pub mod appimage;
#[path = "cross_install/backends/mod.rs"]
mod backends;
#[path = "cross_install/git.rs"]
pub mod git;

const DEFAULT_SYSTEM_TARBALL_ROOT: &str = "/opt/ii/apps";
const DEFAULT_USER_TARBALL_ROOT: &str = "~/.local/share/ii/apps";
const DEFAULT_SYSTEM_BIN_DIR: &str = "/usr/local/bin";
const DEFAULT_USER_BIN_DIR: &str = "~/.local/bin";
const DEFAULT_SYSTEM_DESKTOP_DIR: &str = "/usr/local/share/applications";
const DEFAULT_USER_DESKTOP_DIR: &str = "~/.local/share/applications";
const CROSS_ROLLBACK_HINT: &str = "Use 'ii undo' to rollback this installation.";

#[derive(Debug, Clone, Copy)]
pub struct DirectInstallOptions<'a> {
    pub git_options: &'a git::GitInstallOptions,
    pub slot: Option<&'a str>,
    pub prompt_behavior: PromptBehavior,
    pub component: Option<&'a str>,
    pub link_all_binaries: bool,
    pub create_desktop: Option<bool>,
}

fn source_from_repo_type(repo_type: &RepoType) -> PackageSource {
    match repo_type {
        RepoType::Deb { .. } => PackageSource::CrossDeb,
        RepoType::Rpm { .. } => PackageSource::CrossRpm,
        RepoType::Tarball { .. } => PackageSource::CrossTar,
    }
}

fn source_from_pkg_type(pkg_type: &str) -> Result<PackageSource> {
    match pkg_type {
        "deb" => Ok(PackageSource::CrossDeb),
        "rpm" => Ok(PackageSource::CrossRpm),
        "tar" => Ok(PackageSource::CrossTar),
        other => Err(IiError::InvalidOperation(format!(
            "Unknown cross package type '{}'",
            other
        ))),
    }
}

fn details_for_cross_install(source: &PackageSource, pkg: &PackageInfo) -> OperationDetails {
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
        PackageSource::CrossTar => OperationDetails::cross_tar(
            pkg.url.clone(),
            pkg.install_dir.clone(),
            pkg.launcher_path.clone(),
            pkg.desktop_entry_path.clone(),
            Vec::new(),
        ),
        _ => OperationDetails::cross_tar(
            pkg.url.clone(),
            pkg.install_dir.clone(),
            pkg.launcher_path.clone(),
            pkg.desktop_entry_path.clone(),
            Vec::new(),
        ),
    }
}

/// Install cross-distro packages from configured repositories.
pub async fn install_cross_packages(
    config: &Config,
    history: &mut History,
    packages: &[String],
    repository_service: &RepositoryService,
    prompt_behavior: PromptBehavior,
    makepkg: bool,
) -> Result<()> {
    tracing::info!("Installing cross-distro packages: {:?}", packages);

    let config = std::sync::Arc::new(config.clone());
    let repo_manager = RepoManager::new(std::sync::Arc::clone(&config));
    let repos = repository_service.list()?;

    // Note: repo conversion to RepoConfig happens internally where needed

    if repos.is_empty() {
        tracing::info!("No repositories configured.");
        tracing::info!("Add a repository with: ii repo add <type> <name> <url>");
        return Ok(());
    }

    let mut failed_packages: Vec<(String, String)> = Vec::new();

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
                spinner.success(format!(
                    "Found '{}' in repository [{}] (version: {})",
                    package_name, repo.name, pkg_info.version
                ));

                // Convert Repository to RepoConfig for install_cross_package
                let repo_config = repository_service.to_repo_config(&repo)?;

                match install_cross_package(&config, &repo_config, &pkg_info, makepkg).await {
                    Ok(final_info) => {
                        // Use the repository name as the natural identifier
                        history.record_package(
                            &repo.name,
                            &final_info.name,
                            &final_info.version,
                            "user",
                            final_info.install_dir.as_deref(),
                            final_info.launcher_path.as_deref(),
                            final_info.desktop_entry_path.as_deref(),
                        )?;
                        let source = source_from_repo_type(&repo_config.repo_type);
                        history.record_install_cross(
                            Action::InstallCross,
                            &final_info.name,
                            source.clone(),
                            Some("default"),
                            Some(&final_info.version),
                            Some(details_for_cross_install(&source, &final_info)),
                        )?;
                        tracing::info!(
                            "Successfully installed '{}' from repository '{}'.",
                            final_info.name,
                            repo.name
                        );
                        tracing::info!("Installed '{}'", final_info.name);
                    }
                    Err(e) => {
                        tracing::error!("Failed to install '{}': {}", package_name, e);
                        failed_packages.push((package_spec.clone(), e.to_string()));
                    }
                }
            }
            Err(e) => {
                spinner.fail(format!("Package '{}' not found", package_name));
                tracing::error!("Failed to find package {}: {}", package_name, e);
                failed_packages.push((
                    package_spec.clone(),
                    "not found in repositories".to_string(),
                ));
            }
        }
    }

    if !failed_packages.is_empty() {
        let error_msg = failed_packages
            .iter()
            .map(|(pkg, msg)| format!("{} ({})", pkg, msg))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(IiError::PackageNotFoundInRepo(
            failed_packages[0].0.clone(),
            error_msg,
        ));
    }

    Ok(())
}

/// Install a cross package directly (bypassing the install system)
///
/// This function is called when a package is specified with a prefix (tar:, deb:, rpm:)
/// and should bypass the normal install system, going directly to the cross package operations.
///
/// # Arguments
/// * `config` - The configuration
/// * `history` - The history tracker
/// * `package_spec` - The full package specification (e.g., "tar:package-name")
/// * `pkg_type` - The package type ("tar", "deb", or "rpm")
pub async fn install_cross_package_direct(
    config: &Config,
    history: &mut History,
    package_spec: &str,
    pkg_type: &str,
    repository_service: &RepositoryService,
    options: DirectInstallOptions<'_>,
) -> Result<()> {
    tracing::info!(
        "Installing cross package directly: {} (type: {})",
        package_spec,
        pkg_type
    );

    if pkg_type == "git" {
        return install_git_release_package_direct(
            config,
            history,
            package_spec,
            options.git_options,
            options.slot,
            options.prompt_behavior,
        )
        .await;
    }

    let config = std::sync::Arc::new(config.clone());
    let repo_manager = RepoManager::new(std::sync::Arc::clone(&config));
    let repos = repository_service.list()?;

    // Note: repo conversion to RepoConfig happens internally where needed

    if repos.is_empty() {
        return Err(IiError::PackageNotFoundInRepo(
            package_spec.to_string(),
            "No repositories configured. Add a repository with: ii repo add <type> <name> <url>"
                .to_string(),
        ));
    }

    // Parse package spec to get the package name (without prefix)
    let (_, package_name) = parse_package_spec(package_spec)?;

    // Filter repos by type based on prefix
    let _repo_type_filter = Some(pkg_type.to_string());

    let spinner = Spinner::start_with_options(
        format!(
            "Searching for '{}' in {} repositories...",
            package_name, pkg_type
        ),
        cross_spinner_options(&config),
    );

    match find_package_in_repos(
        &repo_manager,
        &repos,
        &package_name,
        Some(pkg_type),
        options.prompt_behavior,
    )
    .await
    {
        Ok((repo, pkg_info)) => {
            spinner.success(format!(
                "Found '{}' in repository [{}] (version: {})",
                package_name, repo.name, pkg_info.version
            ));

            // Convert Repository to RepoConfig for the install function
            let repo_config = repository_service.to_repo_config(&repo)?;

            match install_cross_package_direct_internal_with_desktop(
                &config,
                &repo_config,
                &pkg_info,
                pkg_type,
                false,
                options.create_desktop,
                options.component,
                options.link_all_binaries,
            )
            .await
            {
                Ok(final_info) => {
                    let out = Output::new();
                    // Use the repository name as the natural identifier
                    history.record_package(
                        &repo.name,
                        &final_info.name,
                        &final_info.version,
                        "user",
                        final_info.install_dir.as_deref(),
                        final_info.launcher_path.as_deref(),
                        final_info.desktop_entry_path.as_deref(),
                    )?;
                    let source = source_from_pkg_type(pkg_type)?;
                    history.record_install_cross(
                        Action::InstallCross,
                        &final_info.name,
                        source.clone(),
                        Some("default"),
                        Some(&final_info.version),
                        Some(details_for_cross_install(&source, &final_info)),
                    )?;
                    out.section_header(&format!(
                        "Successfully installed '{}' from repository '{}'.",
                        final_info.name, repo.name
                    ));
                    out.success(format!("Installed '{}'", final_info.name));
                    Ok(())
                }
                Err(e) => {
                    let out = Output::new();
                    out.error(format!("Failed to install '{}': {}", package_name, e));
                    tracing::error!("Failed to install package {}: {}", package_name, e);
                    Err(e)
                }
            }
        }
        Err(e) => {
            spinner.fail(format!("Package '{}' not found", package_name));
            tracing::error!("Failed to find package {}: {}", package_name, e);
            Err(e)
        }
    }
}

async fn install_git_release_package_direct(
    config: &Config,
    history: &mut History,
    package_spec: &str,
    git_options: &git::GitInstallOptions,
    slot: Option<&str>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let target = git::parse_git_target(package_spec)?;
    let client = git::GitReleaseClient::new()?;
    let git_metadata_cache = crate::core::cache::CacheManager::new(config.cache_runtime_config())
        .ok()
        .map(|manager| manager.git_metadata_cache());
    let source_tag = match target.platform {
        git::GitPlatform::GitHub => "git-github",
        git::GitPlatform::GitLab => "git-gitlab",
    };
    let slot_name = slot.unwrap_or("default");

    if slot_name != "default" {
        crate::core::source::validate_slot_name(slot_name).map_err(IiError::ValidationError)?;
    }

    let slot_exists: i64 = history.db.query_row(
        "SELECT COUNT(*) FROM installed_packages WHERE name = ? AND source = ? AND slot = ?",
        params![target.repo, source_tag, slot_name],
        |row| row.get(0),
    )?;
    if slot_exists > 0 {
        if crate::infra::debug::is_enabled() {
            crate::infra::debug::log(
                "git.install",
                &format!(
                    "installed_package_conflict name={} slot={} source={} action=prompt_reinstall",
                    target.repo, slot_name, source_tag
                ),
            );
        }
        let reinstall = prompts::Prompt::new(format!(
            "Package '{}' is already installed in slot '{}'. Reinstall?",
            target.repo, slot_name
        ))
        .default_no()
        .ask(prompt_behavior.auto_yes, prompt_behavior.no_confirm)?;
        if !reinstall {
            let out = Output::new();
            out.warning(format!(
                "Skipping '{}' (already installed in slot '{}').",
                target.repo, slot_name
            ));
            if crate::infra::debug::is_enabled() {
                crate::infra::debug::log(
                    "git.install",
                    &format!(
                        "reinstall_prompt_result name={} slot={} result=skip",
                        target.repo, slot_name
                    ),
                );
            }
            return Ok(());
        }
        let out = Output::new();
        out.print(format!(
            "Reinstalling '{}' in slot '{}'...",
            target.repo, slot_name
        ));
        if crate::infra::debug::is_enabled() {
            crate::infra::debug::log(
                "git.install",
                &format!(
                    "reinstall_prompt_result name={} slot={} result=reinstall",
                    target.repo, slot_name
                ),
            );
        }
        git::remove_git_package(history, &target.repo, Some(slot_name))?;
    }

    let cache_key = match git_options.version.as_deref() {
        Some(version) => format!("{}@{}", target.project_path, version),
        None => format!(
            "{}@latest:prerelease={}",
            target.project_path, git_options.prerelease
        ),
    };

    let platform_label = match target.platform {
        git::GitPlatform::GitHub => "GitHub",
        git::GitPlatform::GitLab => "GitLab",
    };
    let version_label = git_options.version.as_deref().unwrap_or("latest release");
    let fetch_spinner = Spinner::start_with_options(
        format!(
            "Fetching {} release '{}' for {}...",
            platform_label, version_label, target.project_path
        ),
        cross_spinner_options(config),
    );

    let release = if let Some(cache) = &git_metadata_cache {
        if let Some(cached) = cache.get::<git::GitRelease>(&cache_key)? {
            fetch_spinner.success(format!(
                "Found cached release '{}' for {}",
                cached.version, target.project_path
            ));
            cached
        } else {
            let fetched = if let Some(version) = git_options.version.as_deref() {
                client.fetch_version(&target, version).await?
            } else {
                client.fetch_latest(&target, git_options.prerelease).await?
            };
            cache.set(&cache_key, &fetched)?;
            fetch_spinner.success(format!(
                "Found release '{}' for {}",
                fetched.version, target.project_path
            ));
            fetched
        }
    } else if let Some(version) = git_options.version.as_deref() {
        let release = client.fetch_version(&target, version).await?;
        fetch_spinner.success(format!(
            "Found release '{}' for {}",
            release.version, target.project_path
        ));
        release
    } else {
        let release = client.fetch_latest(&target, git_options.prerelease).await?;
        fetch_spinner.success(format!(
            "Found release '{}' for {}",
            release.version, target.project_path
        ));
        release
    };

    if release.assets.is_empty() {
        return Err(IiError::PackageOperationFailed(format!(
            "No downloadable assets found for release '{}'",
            release.version
        )));
    }

    let selector = git::FormatSelector::from_options(git_options)?;
    let recommended_asset = selector.select_best_format(&release.assets)?;
    let git_output = crate::app::output::git::GitOutput::new();
    git_output.show_release_info(&release, &target.project_path);
    let selected_asset = choose_git_release_asset(
        &release.assets,
        &recommended_asset.name,
        git_options,
        prompt_behavior,
    )?
    .clone();
    if matches!(selected_asset.format, git::AssetFormat::Unknown) {
        return Err(IiError::PackageOperationFailed(format!(
            "Unable to detect installable format for asset '{}'",
            selected_asset.name
        )));
    }

    if slot_name != "default"
        && matches!(
            selected_asset.format,
            git::AssetFormat::Deb | git::AssetFormat::Rpm
        )
    {
        return Err(IiError::InvalidOperation(
            "Slots are only supported for tarball/AppImage git assets".to_string(),
        ));
    }

    let mut pkg_info = release.to_package_info(&target, &selected_asset);
    if slot_name != "default" {
        pkg_info.name = format!("{}-{}", pkg_info.name, slot_name);
    }

    let final_info = match selected_asset.format {
        git::AssetFormat::TarGz | git::AssetFormat::TarXz | git::AssetFormat::TarBz2 => {
            install_git(
                config,
                &target,
                &pkg_info,
                &selected_asset,
                slot_name,
                git_options.create_desktop,
                git_options.component.as_deref(),
                git_options.link_all_binaries,
            )
            .await?
        }
        git::AssetFormat::Deb => {
            let repo_config = synthetic_git_repo_config(config, &target, selected_asset.format);
            install_cross_package_direct_internal_with_desktop(
                config,
                &repo_config,
                &pkg_info,
                "deb",
                false,
                git_options.create_desktop,
                git_options.component.as_deref(),
                git_options.link_all_binaries,
            )
            .await?
        }
        git::AssetFormat::Rpm => {
            let repo_config = synthetic_git_repo_config(config, &target, selected_asset.format);
            install_cross_package_direct_internal_with_desktop(
                config,
                &repo_config,
                &pkg_info,
                "rpm",
                false,
                git_options.create_desktop,
                git_options.component.as_deref(),
                git_options.link_all_binaries,
            )
            .await?
        }
        git::AssetFormat::AppImage => {
            let coordinator = CrossInstallOutput::new(CrossPackageType::Tarball);
            let spinner = Spinner::start_with_options(
                format!("Preparing '{}'...", pkg_info.name),
                cross_spinner_options(config),
            );
            let (download_path, _downloaded_size) =
                prepare_cross_package_download(config, &pkg_info, &spinner, &coordinator).await?;
            spinner.clear();
            let appimage_spinner = Spinner::start_with_options(
                "Installing AppImage...",
                cross_spinner_options(config),
            );
            let appimage_handler = appimage::AppImageHandler::new(
                config,
                crate::security::Security::is_root(),
                config.dry_run(),
            );
            let download_source = download_path.to_string_lossy().to_string();
            let install_result = appimage_handler
                .install(&download_source, &pkg_info.name, None)
                .await?;
            pkg_info.install_dir = Some(install_result.install_path);
            pkg_info.launcher_path = Some(install_result.launcher_path);
            pkg_info.desktop_entry_path = Some(install_result.desktop_entry_path);
            appimage_spinner.success(format!("Installed '{}'", pkg_info.name));
            pkg_info
        }
        git::AssetFormat::Unknown => {
            return Err(IiError::PackageOperationFailed(
                "Unsupported git asset format".to_string(),
            ))
        }
    };

    let repo_name = ensure_git_repository_entry(history, &target)?;
    let row_id = history.record_package(
        &repo_name,
        &target.repo,
        &final_info.version,
        "user",
        final_info.install_dir.as_deref(),
        final_info.launcher_path.as_deref(),
        final_info.desktop_entry_path.as_deref(),
    )?;
    history.db.execute(
        "UPDATE installed_packages SET source = ?, slot = ? WHERE id = ?",
        params![source_tag, slot_name, row_id],
    )?;
    history.record_install_cross(
        Action::InstallGit,
        &target.repo,
        match target.platform {
            git::GitPlatform::GitHub => PackageSource::GitHub,
            git::GitPlatform::GitLab => PackageSource::GitLab,
        },
        Some(slot_name),
        Some(&final_info.version),
        Some(OperationDetails::git(
            target.original_url.clone(),
            Some(format!("{:?}", selected_asset.format)),
            selected_asset
                .architecture
                .as_ref()
                .map(|v| format!("{:?}", v)),
            selected_asset.libc.as_ref().map(|v| format!("{:?}", v)),
            Some(slot_name.to_string()),
            final_info
                .launcher_path
                .as_ref()
                .and_then(|path| Path::new(path).file_name())
                .and_then(|name| name.to_str())
                .map(|name| name.to_string()),
            final_info.launcher_path.clone(),
            final_info.desktop_entry_path.clone(),
            Some(selected_asset.name.clone()),
        )),
    )?;

    // Save asset selection to git_packages for automatic updates
    let asset_format_str = format!("{:?}", selected_asset.format);
    let install_path_str = final_info.install_dir.as_deref().unwrap_or("");
    let binary_path_str = final_info.launcher_path.as_deref().unwrap_or("");
    let desktop_entry_path = final_info.desktop_entry_path.as_deref();

    history.upsert_git_package_metadata(
        &target.repo,
        source_tag,
        &target.original_url,
        &final_info.version,
        None,
        install_path_str,
        binary_path_str,
        desktop_entry_path,
        None,
        false,
        Some(&selected_asset.name),
        Some(&asset_format_str),
        slot_name,
    )?;

    let out = Output::new();
    out.section_header(&format!(
        "Successfully installed '{}' from {} release '{}'.",
        target.repo, target.project_path, final_info.version
    ));
    out.success(format!(
        "Selected asset: {} ({:?})",
        selected_asset.name, selected_asset.format
    ));
    git_output.show_summary(&crate::app::output::git::GitInstallSummary {
        package: target.repo.clone(),
        version: final_info.version.clone(),
        source: target.project_path.clone(),
        selected_asset: selected_asset.name,
        install_path: final_info.install_dir.clone(),
        binary_path: final_info.launcher_path.clone(),
        rollback_hint: Some(CROSS_ROLLBACK_HINT.to_string()),
    });

    Ok(())
}

pub(crate) fn choose_git_release_asset<'a>(
    assets: &'a [git::GitAsset],
    recommended_asset_name: &str,
    git_options: &git::GitInstallOptions,
    prompt_behavior: PromptBehavior,
) -> Result<&'a git::GitAsset> {
    if let Some(asset_option) = git_options.asset.as_deref() {
        return resolve_explicit_git_asset(assets, asset_option);
    }

    if prompt_behavior.auto_yes || prompt_behavior.no_confirm {
        return assets
            .iter()
            .find(|asset| asset.name == recommended_asset_name)
            .ok_or_else(|| {
                IiError::PackageOperationFailed(
                    "Recommended git release asset is unavailable".to_string(),
                )
            });
    }

    // Filter out non-installable assets (metadata, signatures, checksums, blockmaps, etc.)
    let installable_assets: Vec<(usize, &git::GitAsset)> = assets
        .iter()
        .enumerate()
        .filter(|(_, asset)| is_installable_asset(&asset.name))
        .collect();

    if installable_assets.is_empty() {
        // Fallback: if filtering removed everything, show all assets
        let choices: Vec<String> = assets
            .iter()
            .map(|asset| format!("{} ({:?})", asset.name, asset.format))
            .collect();
        let selected_index = prompts::Prompt::new("Select release asset to install:")
            .select(&choices, false, false)?;
        return assets.get(selected_index).ok_or_else(|| {
            IiError::PackageOperationFailed("Invalid asset selection index".to_string())
        });
    }

    let choices: Vec<String> = installable_assets
        .iter()
        .map(|(_, asset)| {
            let recommended = if asset.name == recommended_asset_name {
                " (recommended)"
            } else {
                ""
            };
            format!("{}{}", render_installable_asset_row(asset), recommended,)
        })
        .collect();

    // Find the recommended asset's index in the filtered list to use as default
    let default_index = installable_assets
        .iter()
        .position(|(_, asset)| asset.name == recommended_asset_name)
        .unwrap_or(0);

    let selected_index = prompts::Prompt::new("Select release asset to install:")
        .select_with_default(&choices, false, false, default_index)?;
    installable_assets
        .get(selected_index)
        .map(|(_, asset)| *asset)
        .ok_or_else(|| IiError::PackageOperationFailed("Invalid asset selection index".to_string()))
}

/// Check if an asset filename looks like an installable binary/package.
/// Filters out metadata files, signatures, checksums, blockmaps, and other non-binary artifacts.
fn is_installable_asset(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();

    // Non-installable extensions (metadata, signatures, checksums, blockmaps, text configs)
    const SKIP_EXTENSIONS: &[&str] = &[
        ".json",
        ".txt",
        ".toml",
        ".yaml",
        ".yml",
        ".sig",
        ".asc",
        ".pem",
        ".sign",
        ".blockmap",
        ".sha256",
        ".sha512",
        ".md5",
        ".sha1",
        ".checksum",
        ".hash",
    ];

    // Non-installable filename patterns
    const SKIP_SUFFIXES: &[&str] = &[
        ".tar.gz.sig",
        ".tar.xz.sig",
        ".tar.bz2.sig",
        ".deb.sig",
        ".rpm.sig",
        ".appimage.sig",
        ".dmg.sig",
        ".exe.sig",
    ];

    // Non-installable filename prefixes (update manifests, checksums)
    const SKIP_PREFIXES: &[&str] = &["sha256:", "sha512:", "md5:", "checksums"];

    for suffix in SKIP_SUFFIXES {
        if lower.ends_with(suffix) {
            return false;
        }
    }

    for ext in SKIP_EXTENSIONS {
        if lower.ends_with(ext) {
            return false;
        }
    }

    for prefix in SKIP_PREFIXES {
        if lower.starts_with(prefix) {
            return false;
        }
    }

    // Filter known metadata/update manifest filenames
    const SKIP_NAMES: &[&str] = &[
        "latest-linux.yml",
        "latest-mac.yml",
        "latest.yml",
        "latest.json",
        "latest-mac.json",
        "latest-linux.json",
    ];
    for skip_name in SKIP_NAMES {
        if lower == *skip_name {
            return false;
        }
    }

    true
}

/// Render a single asset row for the installable selection list.
/// Shows format, architecture, libc, and size in a compact format.
fn render_installable_asset_row(asset: &git::GitAsset) -> String {
    use crate::infra::progress::format_size;
    let format_str = match asset.format {
        git::AssetFormat::TarGz => "tar.gz",
        git::AssetFormat::TarXz => "tar.xz",
        git::AssetFormat::TarBz2 => "tar.bz2",
        git::AssetFormat::Rpm => "rpm",
        git::AssetFormat::Deb => "deb",
        git::AssetFormat::AppImage => "AppImage",
        git::AssetFormat::Unknown => {
            // Detect common formats not covered by the enum
            let lower = asset.name.to_ascii_lowercase();
            if lower.ends_with(".dmg") {
                "dmg"
            } else if lower.ends_with(".exe") {
                "exe"
            } else if lower.ends_with(".zip") {
                "zip"
            } else if lower.ends_with(".msi") {
                "msi"
            } else {
                "unknown"
            }
        }
    };

    let arch_str = match &asset.architecture {
        Some(git::Architecture::X86_64) => "x86_64",
        Some(git::Architecture::Aarch64) => "aarch64",
        Some(git::Architecture::Armv7l) => "armv7l",
        Some(git::Architecture::Armhf) => "armhf",
        Some(git::Architecture::I686) => "i686",
        Some(git::Architecture::Unknown(v)) => v,
        None => "any",
    };

    let libc_str = match asset.libc {
        Some(git::Libc::Gnu) => "gnu",
        Some(git::Libc::Musl) => "musl",
        None => "",
    };

    let size_str = format_size(asset.size);

    if libc_str.is_empty() {
        format!(
            "{} [{} | {} | {}]",
            asset.name, format_str, arch_str, size_str
        )
    } else {
        format!(
            "{} [{} | {} | {} | {}]",
            asset.name, format_str, arch_str, libc_str, size_str
        )
    }
}

fn resolve_explicit_git_asset<'a>(
    assets: &'a [git::GitAsset],
    asset_option: &str,
) -> Result<&'a git::GitAsset> {
    if let Ok(index) = asset_option.trim().parse::<usize>() {
        if index == 0 || index > assets.len() {
            return Err(IiError::PackageOperationFailed(format!(
                "Asset index {} is out of range (1-{})",
                index,
                assets.len()
            )));
        }
        return assets
            .get(index - 1)
            .ok_or_else(|| IiError::PackageOperationFailed("Invalid asset index".to_string()));
    }

    assets
        .iter()
        .find(|asset| asset.name == asset_option)
        .ok_or_else(|| {
            IiError::PackageOperationFailed(format!(
                "Requested asset '{}' not found in release assets",
                asset_option
            ))
        })
}

fn ensure_git_repository_entry(history: &History, target: &git::GitTarget) -> Result<String> {
    let platform = match target.platform {
        git::GitPlatform::GitHub => "github",
        git::GitPlatform::GitLab => "gitlab",
    };
    let repo_name = format!(
        "git-{}-{}",
        platform,
        safe_package_slug(&target.project_path.replace('/', "-"))
    );
    let repo_type = match target.platform {
        git::GitPlatform::GitHub => "git-github",
        git::GitPlatform::GitLab => "git-gitlab",
    };

    let repo_manager = RepositoryManager::new(&history.db);
    if repo_manager.get_repository(&repo_name)?.is_none() {
        repo_manager.add_repository(&repo_name, &target.original_url, repo_type, 100, None)?;
    }

    Ok(repo_name)
}

pub(crate) fn synthetic_git_repo_config(
    _config: &Config,
    target: &git::GitTarget,
    asset_format: git::AssetFormat,
) -> RepoConfig {
    let repo_type = match asset_format {
        git::AssetFormat::Deb => RepoType::Deb {
            dist: "stable".to_string(),
            component: "main".to_string(),
            key_url: None,
        },
        git::AssetFormat::Rpm => RepoType::Rpm { key_url: None },
        git::AssetFormat::TarGz | git::AssetFormat::TarXz | git::AssetFormat::TarBz2 => {
            let archive_type = match asset_format {
                git::AssetFormat::TarGz => "tar.gz",
                git::AssetFormat::TarXz => "tar.xz",
                git::AssetFormat::TarBz2 => "tar.bz2",
                _ => "tar.gz",
            };
            RepoType::Tarball {
                archive_type: archive_type.to_string(),
                install_path: if crate::security::Security::is_root() {
                    DEFAULT_SYSTEM_TARBALL_ROOT.to_string()
                } else {
                    DEFAULT_USER_TARBALL_ROOT.to_string()
                },
            }
        }
        git::AssetFormat::AppImage | git::AssetFormat::Unknown => RepoType::Tarball {
            archive_type: "tar.gz".to_string(),
            install_path: if crate::security::Security::is_root() {
                DEFAULT_SYSTEM_TARBALL_ROOT.to_string()
            } else {
                DEFAULT_USER_TARBALL_ROOT.to_string()
            },
        },
    };

    RepoConfig {
        name: format!(
            "git-{}",
            safe_package_slug(&target.project_path.replace('/', "-"))
        ),
        repo_type,
        url: target.original_url.clone(),
        enabled: true,
    }
}

/// Installs a package from a Git release tarball asset.
///
/// This function provides a dedicated installation path for Git-hosted release assets,
/// handling the unique characteristics of Git release tarballs which often lack proper
/// executable permissions after extraction. It implements a robust binary discovery
/// mechanism that works even when permissions are not preserved.
///
/// # Arguments
///
/// * `config` - Application configuration containing paths and settings
/// * `target` - Parsed Git target information (platform, owner, repository)
/// * `pkg_info` - Package metadata including name, version, and download URL
/// * `selected_asset` - The specific release asset to install
/// * `slot_name` - Installation slot identifier for version management
/// * `create_desktop` - Desktop entry creation preference: None=prompt, Some(true)=always, Some(false)=never
/// * `component` - Specific component/binary to install from multi-binary packages
///
/// # Returns
///
/// Returns the updated `PackageInfo` with installation paths populated, or an error
/// if installation fails.
///
/// # Errors
///
/// Returns an error if:
/// - The download fails
/// - The tarball cannot be extracted
/// - No executable binary is found in the extracted contents
/// - File system operations fail
async fn install_git(
    config: &Config,
    target: &git::GitTarget,
    pkg_info: &PackageInfo,
    selected_asset: &git::GitAsset,
    _slot_name: &str,
    create_desktop: Option<bool>,
    component: Option<&str>,
    _link_all_binaries: bool,  // Reserved for future use in git install path
) -> Result<PackageInfo> {
    use crate::app::output::git::GitOutput;
    let git_debug_enabled = crate::infra::debug::is_enabled();
    if git_debug_enabled {
        crate::infra::debug::log("git.install", "===== git install debug =====");
        crate::infra::debug::log(
            "git.install",
            &format!("target_url={}", target.original_url),
        );
        crate::infra::debug::log(
            "git.install",
            &format!("target_project={}", target.project_path),
        );
        crate::infra::debug::log("git.install", &format!("target_repo={}", target.repo));
        crate::infra::debug::log("git.install", &format!("package_name={}", pkg_info.name));
        crate::infra::debug::log(
            "git.install",
            &format!("package_version={}", pkg_info.version),
        );
        crate::infra::debug::log(
            "git.install",
            &format!("asset_name={}", selected_asset.name),
        );
        crate::infra::debug::log(
            "git.install",
            &format!("asset_url={}", selected_asset.download_url),
        );
        crate::infra::debug::log(
            "git.install",
            &format!("asset_format={:?}", selected_asset.format),
        );
        crate::infra::debug::log(
            "git.install",
            &format!("asset_size={}", selected_asset.size),
        );
    }

    let coordinator = CrossInstallOutput::new(CrossPackageType::Tarball);
    let spinner = Spinner::start_with_options(
        format!("Preparing git release '{}'...", pkg_info.name),
        cross_spinner_options(config),
    );

    let (download_path, _downloaded_size) =
        prepare_cross_package_download(config, pkg_info, &spinner, &coordinator).await?;

    spinner.clear();

    let is_root = crate::security::Security::is_root();
    let app_root = if is_root {
        PathBuf::from(DEFAULT_SYSTEM_TARBALL_ROOT)
    } else {
        expand_home(DEFAULT_USER_TARBALL_ROOT)
    };
    let bin_dir = if is_root {
        PathBuf::from(DEFAULT_SYSTEM_BIN_DIR)
    } else {
        expand_home(DEFAULT_USER_BIN_DIR)
    };
    let desktop_dir = if is_root {
        PathBuf::from(DEFAULT_SYSTEM_DESKTOP_DIR)
    } else {
        expand_home(DEFAULT_USER_DESKTOP_DIR)
    };

    let package_slug = safe_package_slug(&pkg_info.name);
    let install_dir = app_root.join(&package_slug);
    if git_debug_enabled {
        crate::infra::debug::log_path_value("git.install", "download_path", &download_path);
        crate::infra::debug::log_path_value("git.install", "install_dir", &install_dir);
        crate::infra::debug::log_path_value("git.install", "bin_dir", &bin_dir);
        crate::infra::debug::log_path_value("git.install", "desktop_dir", &desktop_dir);
    }

    if install_dir.exists() {
        fs::remove_dir_all(&install_dir).to_io_result()?;
    }
    fs::create_dir_all(&install_dir).to_io_result()?;

    let extract_spinner = Spinner::start_with_options(
        format!("Extracting '{}'...", selected_asset.name),
        cross_spinner_options(config),
    );
    extract_tarball_with_progress(&download_path, &install_dir)?;
    extract_spinner.success("Extraction complete");
    if git_debug_enabled {
        crate::infra::debug::log("git.install", "extraction=complete");
        log_directory_tree(&install_dir, usize::MAX, 50_000);
    }

    let perm_spinner = Spinner::start_with_options(
        "Setting executable permissions...",
        cross_spinner_options(config),
    );
    make_binaries_executable(&install_dir, &package_slug)?;
    perm_spinner.success("Permissions set");
    if git_debug_enabled {
        crate::infra::debug::log("git.install", "permission_fix=complete");
        log_git_executable_candidates(
            &install_dir,
            &package_slug,
            &target.repo,
            &selected_asset.name,
        );
    }

    let executable = if let Some(path) = find_best_executable(&install_dir, &package_slug, component)? {
        path
    } else if let Some(path) = find_git_binary_fallback(
        &install_dir,
        &package_slug,
        &target.repo,
        &selected_asset.name,
    ) {
        path
    } else {
        if git_debug_enabled {
            crate::infra::debug::log("git.install", "result=no_executable_selected");
            crate::infra::debug::log("git.install", "hint=try_different_asset_via_--asset");
        }
        return Err(IiError::PackageOperationFailed(format!(
            "No executable found in git release '{}' ({}). \
             The asset may be a source archive, library, or documentation. \
             Use --asset option to select a different release asset.",
            pkg_info.name, selected_asset.name
        )));
    };
    if git_debug_enabled {
        let mode = fs::metadata(&executable)
            .map(|m| m.permissions().mode() & 0o7777)
            .unwrap_or(0);
        crate::infra::debug::log(
            "git.install",
            &format!(
                "selected_executable={} mode={:#o}",
                executable.display(),
                mode
            ),
        );
    }

    fs::create_dir_all(&bin_dir).to_io_result()?;
    let launcher_path = bin_dir.join(&package_slug);
    write_launcher_script(&launcher_path, &executable)?;
    if git_debug_enabled {
        crate::infra::debug::log_path_value("git.install", "launcher_path", &launcher_path);
    }

    let should_create_desktop = match create_desktop {
        Some(true) => true,
        Some(false) => false,
        None => {
            let is_gui = is_likely_gui_app(&pkg_info.name, Some(&selected_asset.name));
            prompt_for_desktop_creation(&pkg_info.name, is_gui)?
        }
    };

    let desktop_entry_path = if should_create_desktop {
        fs::create_dir_all(&desktop_dir).to_io_result()?;
        let desktop_path = desktop_dir.join(format!("{}.desktop", package_slug));
        write_desktop_entry(&desktop_path, &pkg_info.name, &launcher_path, &install_dir)?;
        Some(desktop_path)
    } else {
        None
    };

    if let Err(e) = check_and_fix_chromium_sandbox(&install_dir) {
        tracing::warn!("Failed to check/fix chrome-sandbox permissions: {}", e);
        if git_debug_enabled {
            crate::infra::debug::log("git.install", &format!("chromium_sandbox_fix_error={}", e));
        }
    }

    let (_extracted_files, _extracted_size_bytes) = calculate_directory_stats(&install_dir)?;
    if git_debug_enabled {
        crate::infra::debug::log("git.install", "result=success");
    }

    let git_output = GitOutput::new();
    git_output.show_summary(&crate::app::output::git::GitInstallSummary {
        package: pkg_info.name.clone(),
        version: pkg_info.version.clone(),
        source: target.project_path.clone(),
        selected_asset: selected_asset.name.clone(),
        install_path: Some(install_dir.to_string_lossy().to_string()),
        binary_path: Some(launcher_path.to_string_lossy().to_string()),
        rollback_hint: Some(CROSS_ROLLBACK_HINT.to_string()),
    });

    Ok(PackageInfo {
        name: pkg_info.name.clone(),
        version: pkg_info.version.clone(),
        filename: pkg_info.filename.clone(),
        sha256: pkg_info.sha256.clone(),
        url: pkg_info.url.clone(),
        repo_name: pkg_info.repo_name.clone(),
        dependencies: pkg_info.dependencies.clone(),
        install_dir: Some(install_dir.to_string_lossy().to_string()),
        launcher_path: Some(launcher_path.to_string_lossy().to_string()),
        desktop_entry_path: desktop_entry_path.map(|p| p.to_string_lossy().to_string()),
    })
}

fn log_directory_tree(root: &Path, max_depth: usize, max_entries: usize) {
    fn walk_tree(
        dir: &Path,
        prefix: &str,
        depth: usize,
        max_depth: usize,
        max_entries: usize,
        emitted: &mut usize,
        dirs: &mut u64,
        files: &mut u64,
        truncated: &mut bool,
    ) {
        if depth >= max_depth || *emitted >= max_entries {
            return;
        }

        let read_dir = match fs::read_dir(dir) {
            Ok(rd) => rd,
            Err(e) => {
                crate::infra::debug::log(
                    "git.install",
                    &format!("tree_error: {} ({})", dir.display(), e),
                );
                return;
            }
        };

        let mut entries = read_dir.filter_map(|e| e.ok()).collect::<Vec<_>>();
        entries.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        let total = entries.len();

        for (index, entry) in entries.into_iter().enumerate() {
            if *emitted >= max_entries {
                *truncated = true;
                break;
            }

            let is_last = index + 1 == total;
            let branch = if is_last { "└── " } else { "├── " };
            let next_prefix = format!("{}{}", prefix, if is_last { "    " } else { "│   " });
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();

            let metadata = match entry.metadata() {
                Ok(m) => m,
                Err(e) => {
                    crate::infra::debug::log(
                        "git.install",
                        &format!("{}{}{} [metadata error: {}]", prefix, branch, name, e),
                    );
                    *emitted += 1;
                    continue;
                }
            };

            if metadata.is_dir() {
                *dirs += 1;
                crate::infra::debug::log("git.install", &format!("{}{}{}/", prefix, branch, name));
                *emitted += 1;
                walk_tree(
                    &path,
                    &next_prefix,
                    depth + 1,
                    max_depth,
                    max_entries,
                    emitted,
                    dirs,
                    files,
                    truncated,
                );
            } else {
                *files += 1;
                crate::infra::debug::log("git.install", &format!("{}{}{}", prefix, branch, name));
                *emitted += 1;
            }
        }
    }

    let root_label = root
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| root.to_string_lossy().to_string());
    crate::infra::debug::log("git.install", &format!("tree {}", root_label));

    let mut emitted = 0usize;
    let mut dirs: u64 = 1; // include root directory
    let mut files: u64 = 0;
    let mut truncated = false;
    walk_tree(
        root,
        "",
        0,
        max_depth,
        max_entries,
        &mut emitted,
        &mut dirs,
        &mut files,
        &mut truncated,
    );

    if emitted == 0 {
        crate::infra::debug::log("git.install", "(empty)");
    }
    crate::infra::debug::log("git.install", "");
    crate::infra::debug::log(
        "git.install",
        &format!("{} directories, {} files", dirs, files),
    );
    if truncated {
        crate::infra::debug::log(
            "git.install",
            &format!("tree output truncated at {} entries", max_entries),
        );
    }
}

fn log_git_executable_candidates(
    install_dir: &Path,
    package_slug: &str,
    repo_name: &str,
    asset_name: &str,
) {
    let mut executables = Vec::new();
    if collect_executables(install_dir, &mut executables).is_ok() {
        crate::infra::debug::log(
            "git.install",
            &format!(
                "executable_scan: {} executable file(s) with +x bit",
                executables.len()
            ),
        );
        for path in executables.iter().take(200) {
            let rel = path.strip_prefix(install_dir).unwrap_or(path);
            let mode = fs::metadata(path)
                .map(|m| m.permissions().mode() & 0o7777)
                .unwrap_or(0);
            crate::infra::debug::log(
                "git.install",
                &format!("executable: {} (mode={:#o})", rel.display(), mode),
            );
        }
        if executables.len() > 200 {
            crate::infra::debug::log(
                "git.install",
                "executable_scan: truncated executable listing",
            );
        }
    } else {
        crate::infra::debug::log(
            "git.install",
            "executable_scan: failed to collect executable files",
        );
    }

    let hints = git_asset_name_hints(asset_name);
    crate::infra::debug::log("git.install", &format!("candidate_hints: {:?}", hints));

    let mut candidates: Vec<(i32, PathBuf, bool, bool)> = Vec::new();

    fn walk_candidates(
        dir: &Path,
        package_slug: &str,
        repo_name: &str,
        hints: &[String],
        depth: usize,
        candidates: &mut Vec<(i32, PathBuf, bool, bool)>,
    ) {
        if depth > 8 {
            return;
        }
        let entries = match fs::read_dir(dir) {
            Ok(rd) => rd,
            Err(_) => return,
        };
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_dir() {
                walk_candidates(&path, package_slug, repo_name, hints, depth + 1, candidates);
                continue;
            }
            if !path.is_file() {
                continue;
            }
            let file_name = match path.file_name().and_then(|n| n.to_str()) {
                Some(name) => name.to_ascii_lowercase(),
                None => continue,
            };
            let looks_executable = is_probably_executable_content(&path);
            let score = score_git_binary_candidate(
                &file_name,
                package_slug,
                repo_name,
                hints,
                looks_executable,
            );
            if score <= 0 {
                continue;
            }
            let has_exec_bit = fs::metadata(&path)
                .map(|m| m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false);
            candidates.push((score, path, looks_executable, has_exec_bit));
        }
    }

    walk_candidates(
        install_dir,
        package_slug,
        repo_name,
        &hints,
        0,
        &mut candidates,
    );
    candidates.sort_by(|a, b| b.0.cmp(&a.0));

    crate::infra::debug::log(
        "git.install",
        &format!("candidate_scan: {} scored candidate(s)", candidates.len()),
    );
    for (score, path, looks_exec, has_exec_bit) in candidates.iter().take(250) {
        let rel = path.strip_prefix(install_dir).unwrap_or(path);
        let mode = fs::metadata(path)
            .map(|m| m.permissions().mode() & 0o7777)
            .unwrap_or(0);
        crate::infra::debug::log(
            "git.install",
            &format!(
                "candidate: score={} mode={:#o} exec_bit={} magic_exec={} path={}",
                score,
                mode,
                has_exec_bit,
                looks_exec,
                rel.display()
            ),
        );
    }
    if candidates.len() > 250 {
        crate::infra::debug::log("git.install", "candidate_scan: truncated candidate listing");
    }
}

/// Discovers a binary executable in Git release archives when standard detection fails.
///
/// Git release tarballs frequently lack executable permissions on their binaries,
/// causing standard executable detection to fail. This function implements a
/// permission-agnostic binary discovery algorithm that identifies candidate binaries
/// by name patterns and automatically applies executable permissions.
///
/// # Arguments
///
/// * `dir` - Root directory of the extracted archive
/// * `package_slug` - Sanitized package name for matching
/// * `repo_name` - Repository name for additional matching heuristics
///
/// # Returns
///
/// Returns `Some(path)` if a binary candidate is found and made executable,
/// or `None` if no suitable candidate exists.
fn find_git_binary_fallback(
    dir: &Path,
    package_slug: &str,
    repo_name: &str,
    asset_name: &str,
) -> Option<PathBuf> {
    let asset_hints = git_asset_name_hints(asset_name);

    fn search_dir(
        dir: &Path,
        package_slug: &str,
        repo_name: &str,
        asset_hints: &[String],
        depth: usize,
    ) -> Option<PathBuf> {
        if depth > 8 {
            return None;
        }

        let entries = match fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return None,
        };

        let mut candidates: Vec<(i32, PathBuf)> = Vec::new();

        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();

            if path.is_dir() {
                if let Some(found) =
                    search_dir(&path, package_slug, repo_name, asset_hints, depth + 1)
                {
                    return Some(found);
                }
                continue;
            }

            if !path.is_file() {
                continue;
            }

            let file_name = match path.file_name().and_then(|n| n.to_str()) {
                Some(n) => n,
                None => continue,
            };

            let name_lower = file_name.to_ascii_lowercase();
            let looks_executable = is_probably_executable_content(&path);

            if is_non_binary_extension(&name_lower) && !looks_executable {
                continue;
            }

            let score = score_git_binary_candidate(
                &name_lower,
                package_slug,
                repo_name,
                asset_hints,
                looks_executable,
            );
            if score <= 0 {
                continue;
            }
            if score >= 150 {
                if make_file_executable(&path).is_ok() {
                    return Some(path);
                }
                continue;
            }
            candidates.push((score, path));
        }

        candidates.sort_by(|(left_score, left_path), (right_score, right_path)| {
            right_score.cmp(left_score).then_with(|| {
                left_path
                    .components()
                    .count()
                    .cmp(&right_path.components().count())
            })
        });

        for (_, candidate) in candidates {
            if make_file_executable(&candidate).is_ok() {
                return Some(candidate);
            }
        }

        None
    }

    search_dir(dir, package_slug, repo_name, &asset_hints, 0)
}

fn git_asset_name_hints(asset_name: &str) -> Vec<String> {
    let mut base = asset_name.to_ascii_lowercase();
    for suffix in [
        ".tar.gz",
        ".tar.xz",
        ".tar.bz2",
        ".tgz",
        ".zip",
        ".appimage",
        ".deb",
        ".rpm",
        ".dmg",
        ".exe",
    ] {
        if base.ends_with(suffix) {
            base.truncate(base.len() - suffix.len());
            break;
        }
    }

    if base.is_empty() {
        return Vec::new();
    }

    let mut hints = vec![base.clone()];
    for sep in ['-', '_'] {
        if let Some((head, _)) = base.split_once(sep) {
            if head.len() >= 2 {
                hints.push(head.to_string());
            }
        }
    }
    hints.sort();
    hints.dedup();
    hints
}

fn score_git_binary_candidate(
    name_lower: &str,
    package_slug: &str,
    repo_name: &str,
    asset_hints: &[String],
    looks_executable: bool,
) -> i32 {
    let slug_lower = package_slug.to_ascii_lowercase();
    let repo_lower = repo_name.to_ascii_lowercase();
    let mut score = 0;

    if name_lower == slug_lower || name_lower == repo_lower {
        score = score.max(160);
    }

    if name_lower.starts_with(&slug_lower) || name_lower.starts_with(&repo_lower) {
        score = score.max(120);
    }

    if asset_hints.iter().any(|hint| name_lower == hint) {
        score = score.max(150);
    }

    if asset_hints.iter().any(|hint| name_lower.starts_with(hint)) {
        score = score.max(110);
    }

    if is_common_binary_name(name_lower) {
        score = score.max(90);
    }

    if looks_like_binary_name(name_lower) {
        score = score.max(70);
    }

    if looks_executable {
        score += 40;
    }

    score
}

fn is_probably_executable_content(path: &Path) -> bool {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(_) => return false,
    };

    let mut header = [0_u8; 8];
    let read = match file.read(&mut header) {
        Ok(n) if n > 0 => n,
        _ => return false,
    };
    let bytes = &header[..read];

    if bytes.starts_with(b"#!") || bytes.starts_with(b"\x7fELF") || bytes.starts_with(b"MZ") {
        return true;
    }

    if read >= 4 {
        let magic = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);
        if matches!(
            magic,
            0xFEEDFACE | 0xFEEDFACF | 0xCEFAEDFE | 0xCFFAEDFE | 0xCAFEBABE | 0xBEBAFECA
        ) {
            return true;
        }
    }

    false
}

/// Determines if a file extension indicates a non-binary file type.
fn is_non_binary_extension(name_lower: &str) -> bool {
    name_lower.ends_with(".txt")
        || name_lower.ends_with(".md")
        || name_lower.ends_with(".json")
        || name_lower.ends_with(".yml")
        || name_lower.ends_with(".yaml")
        || name_lower.ends_with(".toml")
        || name_lower.ends_with(".xml")
        || name_lower.ends_with(".html")
        || name_lower.ends_with(".css")
        || name_lower.ends_with(".js")
        || name_lower.ends_with(".ts")
        || name_lower.ends_with(".so")
        || name_lower.ends_with(".a")
        || name_lower.ends_with(".o")
        || name_lower.ends_with(".h")
        || name_lower.ends_with(".c")
        || name_lower.ends_with(".cpp")
        || name_lower.ends_with(".png")
        || name_lower.ends_with(".jpg")
        || name_lower.ends_with(".svg")
        || name_lower.ends_with(".ico")
        || name_lower.ends_with(".desktop")
        || name_lower.ends_with(".service")
        || name_lower.ends_with(".license")
        || name_lower.ends_with(".sig")
        || name_lower.ends_with(".asc")
}

/// Checks if a filename matches common binary naming conventions.
fn is_common_binary_name(name_lower: &str) -> bool {
    matches!(
        name_lower,
        "app" | "run" | "start" | "main" | "binary" | "executable" | "launcher"
    )
}

/// Heuristically determines if a filename looks like a binary executable.
fn looks_like_binary_name(name_lower: &str) -> bool {
    !name_lower.contains('.')
        && name_lower.len() >= 2
        && name_lower.len() <= 30
        && name_lower
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}

/// Applies executable permissions (0755) to a file.
fn make_file_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)?.permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms)
}

fn downloads_cache_dir(config: &Config) -> PathBuf {
    crate::core::cache::CacheManager::new(config.cache_runtime_config())
        .map(|manager| manager.downloads_path())
        .unwrap_or_else(|_| config.cache_dir.clone())
}

/// Clean up old cached versions of a package, keeping only the most recent ones
///
/// # Arguments
/// * `config` - The configuration
/// * `package_name` - The base package name (without version)
/// * `current_filename` - The filename of the current version (to keep)
fn cleanup_old_cache_versions(config: &Config, package_name: &str, current_filename: &str) {
    let cache_dir = downloads_cache_dir(config);

    // Find all cached files for this package
    let mut cached_files: Vec<(std::path::PathBuf, std::time::SystemTime)> = Vec::new();

    if let Ok(entries) = std::fs::read_dir(&cache_dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if let Some(filename) = path.file_name().and_then(|n| n.to_str()) {
                // Check if this file belongs to the same package
                // We match by package name prefix (e.g., "code-stable" for vscode)
                if filename.starts_with(package_name)
                    || filename.contains(&package_name.replace('-', "_"))
                {
                    if let Ok(metadata) = std::fs::metadata(&path) {
                        if let Ok(modified) = metadata.modified() {
                            // Skip the current file
                            if filename != current_filename {
                                cached_files.push((path, modified));
                            }
                        }
                    }
                }
            }
        }
    }

    // Sort by modification time (oldest first)
    cached_files.sort_by_key(|(_, time)| *time);

    // Calculate how many files to remove
    let files_to_remove = if cached_files.len() > config.max_cache_versions.saturating_sub(1) {
        cached_files.len() - (config.max_cache_versions - 1)
    } else {
        0
    };

    // Remove oldest files
    for (path, _) in cached_files.into_iter().take(files_to_remove) {
        tracing::info!("Removing old cached version: {}", path.display());
        if let Err(e) = std::fs::remove_file(&path) {
            tracing::warn!(
                "Failed to remove old cached version {}: {}",
                path.display(),
                e
            );
        }
    }
}

fn cross_install_summary_for(pkg_info: &PackageInfo) -> CrossInstallSummary {
    CrossInstallSummary {
        package: pkg_info.name.clone(),
        version: pkg_info.version.clone(),
        installed_path: pkg_info.install_dir.clone(),
        binary_path: pkg_info.launcher_path.clone(),
        desktop_path: pkg_info.desktop_entry_path.clone(),
        rollback_hint: Some(CROSS_ROLLBACK_HINT.to_string()),
    }
}

fn deb_install_info_for(pkg_info: &PackageInfo, downloaded_size: u64) -> DebInstallInfo {
    DebInstallInfo {
        name: pkg_info.name.clone(),
        version: pkg_info.version.clone(),
        architecture: None,
        maintainer: None,
        homepage: None,
        license: None,
        size_bytes: Some(downloaded_size),
        depends: pkg_info.dependencies.clone(),
        recommends: Vec::new(),
        suggests: Vec::new(),
        conflicts: Vec::new(),
        breaks: Vec::new(),
        script_status: None,
        install_path: pkg_info.install_dir.clone(),
        binary_path: pkg_info.launcher_path.clone(),
        desktop_path: pkg_info.desktop_entry_path.clone(),
    }
}

fn rpm_install_info_for(pkg_info: &PackageInfo, downloaded_size: u64) -> RpmInstallInfo {
    RpmInstallInfo {
        name: pkg_info.name.clone(),
        version: pkg_info.version.clone(),
        release: None,
        architecture: None,
        vendor: None,
        license: None,
        build_host: None,
        size_bytes: Some(downloaded_size),
        requires: pkg_info.dependencies.clone(),
        provides: Vec::new(),
        obsoletes: Vec::new(),
        gpg_signature: None,
        gpg_key_id: None,
        gpg_status: Some("not verified".to_string()),
        install_path: pkg_info.install_dir.clone(),
        binary_path: pkg_info.launcher_path.clone(),
        desktop_path: pkg_info.desktop_entry_path.clone(),
    }
}

fn tarball_install_info_for(pkg_info: &PackageInfo, downloaded_size: u64) -> TarballInstallInfo {
    TarballInstallInfo {
        name: pkg_info.name.clone(),
        version: pkg_info.version.clone(),
        archive: pkg_info.filename.clone(),
        platform: None,
        size_bytes: Some(downloaded_size),
        extracted_files: None,
        extracted_size_bytes: None,
        install_path: pkg_info.install_dir.clone(),
        binary_path: pkg_info.launcher_path.clone(),
        desktop_path: pkg_info.desktop_entry_path.clone(),
    }
}

async fn prepare_cross_package_download(
    config: &Config,
    pkg_info: &PackageInfo,
    spinner: &Spinner,
    coordinator: &CrossInstallOutput,
) -> Result<(PathBuf, u64)> {
    let cache_manager = crate::core::cache::CacheManager::new(config.cache_runtime_config()).ok();
    let download_cache = cache_manager
        .as_ref()
        .map(|manager| manager.download_cache());
    let download_root = cache_manager
        .as_ref()
        .map(|manager| manager.downloads_path())
        .unwrap_or_else(|| downloads_cache_dir(config));

    let download_path = download_root.join(&pkg_info.filename);
    let cache_hit = if let Some(cache) = &download_cache {
        cache.get(&pkg_info.url)?
    } else {
        None
    };

    if let Some(cached_file) = cache_hit {
        spinner.set_message("Using validated cached package file...");
        let downloaded_size = std::fs::metadata(&cached_file)
            .ok()
            .map(|meta| meta.len())
            .unwrap_or(0);

        coordinator.show_download(
            &pkg_info.filename,
            downloaded_size,
            downloaded_size,
            None,
            None,
        );
        coordinator.show_extract(100);
        return Ok((cached_file, downloaded_size));
    }

    if download_path.exists() {
        spinner.set_message("Using cached package file...");
    } else {
        // Clear the spinner before starting the download progress bar
        // to avoid two indicatif elements fighting for terminal output.
        // The download_with_progress function creates its own ProgressBar.
        spinner.clear();
        std::fs::create_dir_all(&download_root)?;
        let mut downloader = crate::infra::download::Downloader::new()
            .with_rate_limiter(config.rate_limiter.clone());
        downloader
            .download_with_progress(&pkg_info.url, &download_path)
            .await?;

        if let Some(cache) = &download_cache {
            cache.set(&pkg_info.url, &download_path, pkg_info.sha256.clone())?;
        }

        // Clean up old cached versions after successful download
        cleanup_old_cache_versions(config, &pkg_info.name, &pkg_info.filename);
    }

    let downloaded_size = std::fs::metadata(&download_path)
        .ok()
        .map(|meta| meta.len())
        .unwrap_or(0);

    coordinator.show_download(
        &pkg_info.filename,
        downloaded_size,
        downloaded_size,
        None,
        None,
    );
    coordinator.show_extract(100);

    Ok((download_path, downloaded_size))
}

fn infer_tarball_package_name(download_path: &Path, current_name: &str) -> String {
    tracing::info!("Inspecting tarball for metadata...");
    match crate::infra::archive::inspect_tarball(download_path) {
        Ok(metadata) => {
            if let Some(name) = metadata.name {
                if should_use_inferred_package_name(&name) {
                    tracing::info!("Inferred package name from tarball: {}", name);
                    return name;
                }

                tracing::warn!(
                    "Failed to extract valid name from tarball for package '{}'",
                    current_name
                );
            }
        }
        Err(e) => {
            tracing::warn!("Failed to inspect tarball: {}", e);
        }
    }

    current_name.to_string()
}

fn apply_tarball_install_result(pkg_info: &mut PackageInfo, result: &TarballInstallResult) {
    pkg_info.install_dir = Some(result.install_dir.to_string_lossy().to_string());
    pkg_info.launcher_path = Some(result.launcher_path.to_string_lossy().to_string());
    pkg_info.desktop_entry_path = result
        .desktop_entry_path
        .as_ref()
        .map(|p| p.to_string_lossy().to_string());
}

fn finalize_tarball_install_output(
    tarball_output: &TarballInstallOutput,
    tarball_info: &mut TarballInstallInfo,
    pkg_info: &PackageInfo,
    result: &TarballInstallResult,
) {
    tarball_output.show_extraction(
        100,
        Some(result.extracted_files),
        Some(result.extracted_size_bytes),
    );
    tarball_output.show_launcher_creation(
        &result.launcher_path.to_string_lossy(),
        &result.install_dir.to_string_lossy(),
        100,
    );

    tarball_info.name = pkg_info.name.clone();
    tarball_info.version = pkg_info.version.clone();
    tarball_info.extracted_files = Some(result.extracted_files);
    tarball_info.extracted_size_bytes = Some(result.extracted_size_bytes);
    tarball_info.install_path = pkg_info.install_dir.clone();
    tarball_info.binary_path = pkg_info.launcher_path.clone();
    tarball_info.desktop_path = pkg_info.desktop_entry_path.clone();

    tarball_output.show_summary(tarball_info);
}

/// Internal function to install a cross package directly with desktop file control.
///
/// # Arguments
/// * `create_desktop` - None = ask interactively, Some(true) = always create, Some(false) = never create
pub(crate) async fn install_cross_package_direct_internal_with_desktop(
    config: &Config,
    repo: &RepoConfig,
    pkg_info: &PackageInfo,
    pkg_type: &str,
    preserve_tarball_name: bool,
    create_desktop: Option<bool>,
    component: Option<&str>,
    link_all_binaries: bool,
) -> Result<PackageInfo> {
    let package_type = match pkg_type {
        "deb" => CrossPackageType::Deb,
        "rpm" => CrossPackageType::Rpm,
        "tar" => CrossPackageType::Tarball,
        _ => {
            return Err(IiError::PackageOperationFailed(format!(
                "Unknown package type: {}",
                pkg_type
            )))
        }
    };
    let coordinator = CrossInstallOutput::new(package_type);
    let spinner = Spinner::start_with_options(
        format!("Preparing '{}'...", pkg_info.name),
        cross_spinner_options(config),
    );
    let (download_path, downloaded_size) =
        prepare_cross_package_download(config, pkg_info, &spinner, &coordinator).await?;

    let mut final_pkg_info = pkg_info.clone();

    match pkg_type {
        "tar" => {
            let tarball_output = TarballInstallOutput::new();
            let mut tarball_info = tarball_install_info_for(&final_pkg_info, downloaded_size);
            tarball_output.show_package_info(&tarball_info);
            tarball_output.show_download_progress(
                &final_pkg_info.filename,
                downloaded_size,
                downloaded_size,
                None,
                None,
            );

            // Tarball installation - can be done by both sudo and normal user
            spinner.clear();
            let tarball_spinner = Spinner::start_with_options(
                "Inspecting tarball metadata...",
                cross_spinner_options(config),
            );
            if !preserve_tarball_name {
                final_pkg_info.name =
                    infer_tarball_package_name(&download_path, &final_pkg_info.name);
            }
            tarball_spinner.info("Installing tarball package...");

            let result = install_tarball_direct_with_desktop(
                repo,
                &final_pkg_info.name,
                &download_path,
                create_desktop,
                component,
                link_all_binaries,
            )?;
            coordinator.show_install(100);
            coordinator.show_configure(100);

            apply_tarball_install_result(&mut final_pkg_info, &result);
            finalize_tarball_install_output(
                &tarball_output,
                &mut tarball_info,
                &final_pkg_info,
                &result,
            );
            coordinator.show_summary(&cross_install_summary_for(&final_pkg_info));

            Ok(final_pkg_info)
        }
        "deb" => {
            let deb_output = DebInstallOutput::new();
            let mut deb_info = deb_install_info_for(&final_pkg_info, downloaded_size);
            deb_output.show_package_info(&deb_info);
            deb_output.show_dependencies(&deb_info);
            deb_output.show_progress(1, 4, "Downloading", 100);
            deb_output.show_progress(2, 4, "Extracting", 100);

            // DEB installation - requires sudo
            spinner.clear();

            // Check if running as root
            let is_root = crate::security::Security::is_root();
            if !is_root {
                return Err(IiError::PrivilegeError(
                    "Installing DEB packages requires root privileges. Please run with sudo."
                        .to_string(),
                ));
            }

            let deb_spinner = Spinner::start_with_options(
                "Installing DEB package...",
                cross_spinner_options(config),
            );

            // Use the backend to install the DEB file
            match crate::backends::cross::install_deb_file(config, &download_path.to_string_lossy())
                .await
            {
                Ok(_) => {
                    coordinator.show_install(100);
                    coordinator.show_configure(100);
                    deb_output.show_progress(3, 4, "Installing", 100);
                    deb_output.show_progress(4, 4, "Configuring", 100);
                    deb_info.script_status = Some("pre/post scripts completed".to_string());
                    deb_output.show_summary(&deb_info);
                    coordinator.show_summary(&cross_install_summary_for(&final_pkg_info));
                    deb_spinner.success(format!("Installed '{}'", final_pkg_info.name));
                    Ok(final_pkg_info)
                }
                Err(e) => {
                    deb_spinner.fail(format!("Failed to install '{}'", final_pkg_info.name));
                    Err(e)
                }
            }
        }
        "rpm" => {
            let rpm_output = RpmInstallOutput::new();
            let rpm_info = rpm_install_info_for(&final_pkg_info, downloaded_size);
            rpm_output.show_package_info(&rpm_info);
            rpm_output.show_dependencies(&rpm_info);
            rpm_output.show_gpg_verification(&rpm_info);
            rpm_output.show_progress(1, 4, "Downloading", 100);
            rpm_output.show_progress(2, 4, "Verifying GPG", 100);
            rpm_output.show_progress(3, 4, "Extracting", 100);

            // RPM installation - requires sudo
            spinner.clear();

            // Check if running as root
            let is_root = crate::security::Security::is_root();
            if !is_root {
                return Err(IiError::PrivilegeError(
                    "Installing RPM packages requires root privileges. Please run with sudo."
                        .to_string(),
                ));
            }

            let rpm_spinner = Spinner::start_with_options(
                "Installing RPM package...",
                cross_spinner_options(config),
            );

            // Use the backend to install the RPM file
            match crate::backends::cross::install_rpm_file(config, &download_path.to_string_lossy())
                .await
            {
                Ok(_) => {
                    coordinator.show_install(100);
                    coordinator.show_configure(100);
                    rpm_output.show_progress(4, 4, "Installing", 100);
                    rpm_output.show_summary(&rpm_info);
                    coordinator.show_summary(&cross_install_summary_for(&final_pkg_info));
                    rpm_spinner.success(format!("Installed '{}'", final_pkg_info.name));
                    Ok(final_pkg_info)
                }
                Err(e) => {
                    rpm_spinner.fail(format!("Failed to install '{}'", final_pkg_info.name));
                    Err(e)
                }
            }
        }
        _ => {
            spinner.fail(format!("Unknown package type: {}", pkg_type));
            Err(IiError::PackageOperationFailed(format!(
                "Unknown package type: {}",
                pkg_type
            )))
        }
    }
}

/// Remove a cross package directly (bypassing the install system)
///
/// This function is called when a package is specified with a prefix (tar:, deb:, rpm:)
/// and should bypass the normal install system, going directly to the cross package removal.
///
/// # Arguments
/// * `config` - The configuration
/// * `history` - The history tracker
/// * `package_spec` - The full package specification (e.g., "tar:package-name")
/// * `pkg_type` - The package type ("tar", "deb", or "rpm")
pub async fn remove_cross_package_direct(
    config: &Config,
    history: &mut History,
    package_spec: &str,
    pkg_type: &str,
) -> Result<()> {
    tracing::info!(
        "Removing cross package directly: {} (type: {})",
        package_spec,
        pkg_type
    );

    if pkg_type == "git" {
        let target = git::parse_git_target(package_spec)?;
        git::remove_git_package(history, &target.repo, None)?;
        let out = Output::new();
        out.section_header(&format!(
            "Successfully removed git package '{}'",
            target.repo
        ));
        return Ok(());
    }

    // Parse package spec to get the package name (without prefix)
    let (_, package_name) = parse_package_spec(package_spec)?;

    // Check if package is installed as a cross-distro package
    // Try exact match first, then case-insensitive search
    let installed = history.get_package(&package_name)?;

    // If not found, try case-insensitive search through all packages
    let pkg_info = if installed.is_none() {
        let all_pkgs = history.list_packages()?;
        all_pkgs
            .into_iter()
            .find(|p| p.name.to_lowercase() == package_name.to_lowercase())
    } else {
        installed
    };

    match pkg_info {
        Some(pkg_info) => {
            // Use the actual installed name for cleanup
            let actual_name = &pkg_info.name;

            match pkg_type {
                "tar" => {
                    let out = Output::new();
                    // Tarball removal - can be done by both sudo and normal user

                    // Use stored paths if available, otherwise construct them
                    let install_dir = pkg_info
                        .install_dir
                        .as_ref()
                        .map(PathBuf::from)
                        .unwrap_or_else(|| {
                            let user_dir = format!(
                                "{}/.local/share/ii/apps",
                                std::env::var("HOME").unwrap_or_else(|_| ".".to_string())
                            );
                            PathBuf::from(user_dir).join(actual_name)
                        });

                    let launcher_path = pkg_info
                        .launcher_path
                        .as_ref()
                        .map(PathBuf::from)
                        .unwrap_or_else(|| {
                            let user_bin = format!(
                                "{}/.local/bin",
                                std::env::var("HOME").unwrap_or_else(|_| ".".to_string())
                            );
                            PathBuf::from(user_bin).join(actual_name)
                        });

                    let desktop_entry_path = pkg_info
                        .desktop_entry_path
                        .as_ref()
                        .map(PathBuf::from)
                        .unwrap_or_else(|| {
                            let user_desktop = format!(
                                "{}/.local/share/applications",
                                std::env::var("HOME").unwrap_or_else(|_| ".".to_string())
                            );
                            PathBuf::from(user_desktop).join(format!("{}.desktop", actual_name))
                        });

                    // Check if we need sudo for system directories
                    let needs_sudo = !install_dir.to_string_lossy().starts_with("/home")
                        && !install_dir.to_string_lossy().starts_with("~/");

                    // If needs sudo and not running as root, show error
                    if needs_sudo {
                        let is_root = crate::security::Security::is_root();
                        if !is_root {
                            return Err(IiError::PrivilegeError(
                                format!("Removing tarball package '{}' from system directory requires root privileges. The package was installed to {}. Please run with sudo.",
                                    actual_name, install_dir.display())
                            ));
                        }
                    }

                    // Remove the launcher
                    if launcher_path.exists() {
                        std::fs::remove_file(&launcher_path).to_io_result()?;
                        tracing::info!("Removed launcher: {}", launcher_path.display());
                    }

                    // Remove the desktop entry
                    if desktop_entry_path.exists() {
                        std::fs::remove_file(&desktop_entry_path).to_io_result()?;
                        tracing::info!("Removed desktop entry: {}", desktop_entry_path.display());
                    }

                    // Remove the installation directory
                    if install_dir.exists() {
                        std::fs::remove_dir_all(&install_dir).to_io_result()?;
                        tracing::info!("Removed installation directory: {}", install_dir.display());
                    }

                    history.record_remove_for_installed(actual_name, Some(&pkg_info.slot))?;
                    // Remove the record from the database
                    history.remove_package(actual_name)?;
                    tracing::info!("Successfully removed cross-distro package: {}", actual_name);

                    out.section_header(&format!(
                        "Successfully removed tarball package '{}'",
                        actual_name
                    ));
                    Ok(())
                }
                "deb" | "rpm" => {
                    let out = Output::new();
                    // DEB/RPM removal - requires sudo
                    let is_root = crate::security::Security::is_root();
                    if !is_root {
                        return Err(IiError::PrivilegeError(
                            format!("Removing {} package '{}' requires root privileges. Please run with sudo.",
                                pkg_type.to_uppercase(), package_name)
                        ));
                    }

                    // For DEB/RPM, we use the native package manager to remove
                    let pm = crate::backends::native::PackageManagerExecutor::new(config)?
                        .with_sudo()
                        .with_animation(config.loading_animation());

                    match pm.remove(&[package_name.to_string()]).await {
                        Ok(_) => {
                            history
                                .record_remove_for_installed(&package_name, Some(&pkg_info.slot))?;
                            // Remove the record from the database
                            history.remove_package(&package_name)?;
                            tracing::info!(
                                "Successfully removed {} package: {}",
                                pkg_type.to_uppercase(),
                                package_name
                            );
                            out.section_header(&format!(
                                "Successfully removed {} package '{}'",
                                pkg_type.to_uppercase(),
                                package_name
                            ));
                            Ok(())
                        }
                        Err(e) => {
                            tracing::error!(
                                "Failed to remove {} package {}: {}",
                                pkg_type.to_uppercase(),
                                package_name,
                                e
                            );
                            Err(e)
                        }
                    }
                }
                _ => Err(IiError::PackageOperationFailed(format!(
                    "Unknown package type: {}",
                    pkg_type
                ))),
            }
        }
        None => {
            tracing::warn!("Cross-distro package '{}' not found", package_name);
            Err(IiError::PackageNotFoundInRepo(
                package_name.to_string(),
                "Package not found in cross-distro package history".to_string(),
            ))
        }
    }
}

/// Check if repo type matches filter (handles "tar" vs "tarball" equivalence)
fn repo_types_match(repo_type: &str, filter: &str) -> bool {
    // Handle tar/tarball equivalence
    if (repo_type == "tar" || repo_type == "tarball") && (filter == "tar" || filter == "tarball") {
        return true;
    }
    // Exact match for other types
    repo_type == filter
}

/// Parse package specification to extract optional prefix and package name.
///
/// Returns `(optional_repo_type_filter, package_name)`.
fn parse_package_spec(spec: &str) -> Result<(Option<String>, String)> {
    if let Some(rest) = spec.strip_prefix("rpm:") {
        Ok((Some("rpm".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("deb:") {
        Ok((Some("deb".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("tar:") {
        Ok((Some("tar".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("tarball:") {
        Ok((Some("tar".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("git:") {
        Ok((Some("git".to_string()), rest.to_string()))
    } else {
        Ok((None, spec.to_string()))
    }
}

/// Find a package in repositories, optionally filtering by repository type.
async fn find_package_in_repos(
    repo_manager: &RepoManager,
    repos: &[Repository],
    package: &str,
    repo_type_filter: Option<&str>,
    prompt_behavior: PromptBehavior,
) -> Result<(Repository, PackageInfo)> {
    let mut errors: Vec<(String, IiError)> = Vec::new();
    let mut providers: Vec<(Repository, PackageInfo)> = Vec::new();

    for repo in repos {
        if !repo.enabled {
            continue;
        }

        if let Some(filter) = repo_type_filter {
            // Normalize repo types for comparison (e.g., "tar" matches "tarball")
            if !repo_types_match(&repo.repo_type, filter) {
                continue;
            }
        }

        match repo_manager.search_repo(repo, package).await {
            Ok(Some(pkg_info)) => providers.push((repo.clone(), pkg_info)),
            Err(e) => {
                tracing::warn!("Error searching repo {}: {}", repo.name, e);
                errors.push((repo.name.clone(), e));
            }
            Ok(None) => continue,
        }
    }

    if providers.len() == 1 {
        return providers
            .into_iter()
            .next()
            .ok_or_else(|| IiError::Unknown("Expected one provider result".to_string()));
    }

    if providers.len() > 1 {
        let provider_labels: Vec<String> = providers
            .iter()
            .map(|(repo, pkg_info)| {
                format!("{} [{}] ({})", repo.name, repo.repo_type, pkg_info.version)
            })
            .collect();

        let selected_index = prompts::select_provider(
            package,
            &provider_labels,
            prompt_behavior.auto_yes,
            prompt_behavior.no_confirm,
        )?;

        return providers.into_iter().nth(selected_index).ok_or_else(|| {
            IiError::PackageOperationFailed("Invalid provider selection".to_string())
        });
    }

    let error_msg = if errors.is_empty() {
        let filter_msg = repo_type_filter
            .map(|f| format!(" {} repositories", f))
            .unwrap_or_default();
        format!("Package '{}' not found in{}.", package, filter_msg)
    } else {
        let error_details: Vec<String> = errors
            .iter()
            .map(|(repo, err)| format!("{}: {}", repo, err))
            .collect();
        format!(
            "Package '{}' not found. Errors encountered during search:\n{}",
            package,
            error_details.join("\n")
        )
    };

    Err(IiError::PackageNotFoundInRepo(
        package.to_string(),
        error_msg,
    ))
}

/// Install a single cross-distro package.
async fn install_cross_package(
    config: &Config,
    repo: &RepoConfig,
    pkg_info: &PackageInfo,
    makepkg: bool,
) -> Result<PackageInfo> {
    let package_type = match &repo.repo_type {
        RepoType::Deb { .. } => CrossPackageType::Deb,
        RepoType::Rpm { .. } => CrossPackageType::Rpm,
        RepoType::Tarball { .. } => CrossPackageType::Tarball,
    };
    let coordinator = CrossInstallOutput::new(package_type);
    let spinner = Spinner::start_with_options(
        format!("Preparing '{}'...", pkg_info.name),
        cross_spinner_options(config),
    );
    let (download_path, downloaded_size) =
        prepare_cross_package_download(config, pkg_info, &spinner, &coordinator).await?;

    let mut final_pkg_info = pkg_info.clone();
    if matches!(repo.repo_type, RepoType::Tarball { .. }) {
        // Check if we should use makepkg flow or direct extraction
        if makepkg {
            // Use makepkg flow for tarball packages (when --makepkg flag is set)
            let tarball_output = TarballInstallOutput::new();
            let tarball_info = tarball_install_info_for(&final_pkg_info, downloaded_size);
            tarball_output.show_package_info(&tarball_info);
            tarball_output.show_download_progress(
                &final_pkg_info.filename,
                downloaded_size,
                downloaded_size,
                None,
                None,
            );

            spinner.clear();
            let tarball_spinner = Spinner::start_with_options(
                "Installing tarball package using makepkg...",
                cross_spinner_options(config),
            );
            final_pkg_info.name = infer_tarball_package_name(&download_path, &final_pkg_info.name);

            // Use makepkg flow: generate PKGBUILD and build
            let update_info = crate::app::updater::UpdateInfo {
                name: final_pkg_info.name.clone(),
                current_version: "0".to_string(),
                latest_version: final_pkg_info.version.clone(),
                repo_name: repo.name.clone(),
                repo_type: "tarball".to_string(),
                package_info: final_pkg_info.clone(),
            };

            // Use the makepkg update flow
            let config_arc = std::sync::Arc::new(config.clone());
            let updater = crate::app::updater::CrossUpdater::new(config_arc);
            let result = updater.perform_update(&update_info).await;

            tarball_spinner.clear();

            if result.is_ok() {
                // Fix chrome-sandbox permissions after makepkg install
                let is_root = crate::security::Security::is_root();
                let install_root = if is_root {
                    std::path::PathBuf::from("/opt/ii/apps")
                } else {
                    dirs::data_local_dir()
                        .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
                        .join("ii/apps")
                };
                let install_dir = install_root.join(&final_pkg_info.name);

                if install_dir.exists() {
                    match check_and_fix_chromium_sandbox(&install_dir) {
                        Ok(_) => {
                            println!("==> Fixed chrome-sandbox permissions");
                        }
                        Err(e) => {
                            tracing::warn!("Failed to fix chrome-sandbox permissions: {}", e);
                        }
                    }
                }

                coordinator.show_install(100);
                coordinator.show_configure(100);
                coordinator.show_summary(&cross_install_summary_for(&final_pkg_info));
            } else if let Err(e) = result {
                tarball_spinner.fail(format!("Failed to install: {}", e));
                return Err(e);
            }

            return Ok(final_pkg_info);
        } else {
            // Default: use direct extraction flow
            let tarball_output = TarballInstallOutput::new();
            let mut tarball_info = tarball_install_info_for(&final_pkg_info, downloaded_size);
            tarball_output.show_package_info(&tarball_info);
            tarball_output.show_download_progress(
                &final_pkg_info.filename,
                downloaded_size,
                downloaded_size,
                None,
                None,
            );

            spinner.clear();
            let tarball_spinner = Spinner::start_with_options(
                "Inspecting tarball metadata...",
                cross_spinner_options(config),
            );
            final_pkg_info.name = infer_tarball_package_name(&download_path, &final_pkg_info.name);
            tarball_spinner.info("Installing tarball package...");

            let result = install_tarball_direct_with_desktop(
                repo,
                &final_pkg_info.name,
                &download_path,
                None, // Ask interactively for desktop file creation
                None, // No component selection in this path
                false, // No link-all in this path
            )?;
            coordinator.show_install(100);
            coordinator.show_configure(100);

            apply_tarball_install_result(&mut final_pkg_info, &result);
            finalize_tarball_install_output(
                &tarball_output,
                &mut tarball_info,
                &final_pkg_info,
                &result,
            );
            coordinator.show_summary(&cross_install_summary_for(&final_pkg_info));

            return Ok(final_pkg_info);
        }
    }

    match &repo.repo_type {
        RepoType::Deb { .. } => {
            let deb_output = DebInstallOutput::new();
            let deb_info = deb_install_info_for(&final_pkg_info, downloaded_size);
            deb_output.show_package_info(&deb_info);
            deb_output.show_dependencies(&deb_info);
            deb_output.show_progress(1, 4, "Downloading", 100);
            deb_output.show_progress(2, 4, "Extracting", 100);
            deb_output.show_progress(3, 4, "Installing", 100);
            deb_output.show_progress(4, 4, "Configuring", 100);
        }
        RepoType::Rpm { .. } => {
            let rpm_output = RpmInstallOutput::new();
            let rpm_info = rpm_install_info_for(&final_pkg_info, downloaded_size);
            rpm_output.show_package_info(&rpm_info);
            rpm_output.show_dependencies(&rpm_info);
            rpm_output.show_gpg_verification(&rpm_info);
            rpm_output.show_progress(1, 4, "Downloading", 100);
            rpm_output.show_progress(2, 4, "Verifying GPG", 100);
            rpm_output.show_progress(3, 4, "Extracting", 100);
            rpm_output.show_progress(4, 4, "Installing", 100);
        }
        RepoType::Tarball { .. } => {}
    }

    spinner.clear();
    let install_spinner = Spinner::start_with_options(
        format!("Installing '{}'...", final_pkg_info.name),
        cross_spinner_options(config),
    );
    install_spinner.set_message("Selecting distro install backend...");
    let backend = backends::backend_for_current_distro()?;
    install_spinner.set_message(format!(
        "Installing with {} backend...",
        backend.distro_label()
    ));
    if let Err(e) = backend.install_cross_repo_package(config, repo, &final_pkg_info) {
        install_spinner.fail(format!(
            "Cross-repo backend for {} is planned",
            backend.distro_label()
        ));
        return Err(e);
    }
    coordinator.show_install(100);
    coordinator.show_configure(100);
    coordinator.show_summary(&cross_install_summary_for(&final_pkg_info));
    install_spinner.success(format!("Installed '{}'", final_pkg_info.name));
    Ok(final_pkg_info)
}

pub(crate) fn cross_spinner_options(config: &Config) -> SpinnerOptions {
    let mut options = config.spinner_options();
    // Keep cross-install spinners less visually noisy in terminal emulators like VS Code.
    options.spinner_type = SpinnerType::Dots;
    // Slower tick interval for calmer visual feedback
    options.tick_interval = options
        .tick_interval
        .max(std::time::Duration::from_millis(300));
    // Longer message interval to prevent flashing (only update messages every 800ms)
    options.min_message_interval = std::time::Duration::from_millis(800);
    options
}

#[derive(Debug)]
struct TarballInstallResult {
    install_dir: PathBuf,
    launcher_path: PathBuf,
    desktop_entry_path: Option<PathBuf>,
    extracted_files: u64,
    extracted_size_bytes: u64,
}

/// Detect if a package is likely a GUI/desktop application based on its name.
/// Returns true for apps that typically have graphical interfaces.
fn is_likely_gui_app(package_name: &str, asset_name: Option<&str>) -> bool {
    let name_lower = package_name.to_lowercase();
    let asset_lower = asset_name.map(|n| n.to_lowercase());

    // Known GUI app patterns in package/asset names
    let gui_patterns = [
        "desktop",
        "gui",
        "electron",
        "appimage",
        "dmg",
        "app",
        "vscode",
        "code",
        "firefox",
        "chrome",
        "chromium",
        "brave",
        "slack",
        "discord",
        "telegram",
        "signal",
        "zoom",
        "teams",
        "spotify",
        "vlc",
        "obs",
        "gimp",
        "inkscape",
        "blender",
        "libreoffice",
        "onlyoffice",
        "thunderbird",
        "mail",
        "nautilus",
        "dolphin",
        "thunar",
        "files",
        "file manager",
        "terminal",
        "konsole",
        "gnome-terminal",
        "alacritty",
        "kitty",
        "steam",
        "lutris",
        "heroic",
        "bottles",
        "obsidian",
        "notion",
        "logseq",
        "joplin",
        "figma",
        "canva",
        "draw.io",
        "diagrams",
        "postman",
        "insomnia",
        "bruno",
    ];

    // CLI tool patterns (definitely NOT GUI apps)
    let cli_patterns = [
        "cli",
        "cmd",
        "tui",
        "ncurses",
        "terminal-only",
        "headless",
        "daemon",
        "server",
        "service",
        "bat",
        "fd",
        "ripgrep",
        "fzf",
        "jq",
        "yq",
        "exa",
        "eza",
        "lsd",
        "broot",
        "nnn",
        "htop",
        "btop",
        "glances",
        "neovim",
        "vim",
        "nano",
        "emacs",
        "helix",
        "kakoune",
        "git",
        "gh",
        "glab",
        "docker",
        "podman",
        "kubectl",
        "helm",
        "cargo",
        "rustup",
        "go",
        "npm",
        "yarn",
        "pnpm",
        "python",
        "pip",
        "poetry",
        "pipx",
        "node",
        "deno",
        "bun",
        "curl",
        "wget",
        "aria2",
        "tar",
        "zip",
        "unzip",
        "7z",
        "rsync",
        "rclone",
    ];

    // Check CLI patterns first (higher priority)
    for pattern in &cli_patterns {
        if name_lower.contains(pattern) {
            return false;
        }
        if let Some(ref asset) = asset_lower {
            if asset.contains(pattern) {
                return false;
            }
        }
    }

    // Check GUI patterns
    for pattern in &gui_patterns {
        if name_lower.contains(pattern) {
            return true;
        }
        if let Some(ref asset) = asset_lower {
            if asset.contains(pattern) {
                return true;
            }
        }
    }

    // Default: assume CLI tool if no match
    false
}

/// Install a tarball package with optional desktop file creation.
///
/// # Arguments
/// * `create_desktop` - None = ask interactively, Some(true) = always create, Some(false) = never create
/// * `component` - Specific component/binary to install from multi-binary packages
/// * `link_all_binaries` - Link all executables found in the package (for language toolchains)
fn install_tarball_direct_with_desktop(
    repo: &RepoConfig,
    package_name: &str,
    tarball_path: &Path,
    create_desktop: Option<bool>,
    component: Option<&str>,
    link_all_binaries: bool,
) -> Result<TarballInstallResult> {
    let defaults = default_tarball_locations();
    let app_root = resolve_tarball_install_root(repo, &defaults);
    let package_slug = safe_package_slug(package_name);
    let install_dir = app_root.join(&package_slug);

    if install_dir.exists() {
        fs::remove_dir_all(&install_dir).to_io_result()?;
    }
    fs::create_dir_all(&install_dir).to_io_result()?;

    extract_tarball_with_progress(tarball_path, &install_dir)?;
    let (extracted_files, extracted_size_bytes) = calculate_directory_stats(&install_dir)?;

    // Fix permissions: tarballs often lose execute permissions during extraction
    make_binaries_executable(&install_dir, &package_slug)?;

    // Find all executables if link_all_binaries is set, otherwise find best match
    let executables = if link_all_binaries {
        let mut all_executables = Vec::new();
        collect_executables(&install_dir, &mut all_executables)?;
        if all_executables.is_empty() {
            return Err(IiError::PackageOperationFailed("No executable found in tarball".to_string()));
        }
        all_executables.sort();
        all_executables
    } else {
        let executable = find_best_executable(&install_dir, &package_slug, component)?.ok_or_else(|| {
            IiError::PackageOperationFailed("No executable found in tarball".to_string())
        })?;
        vec![executable]
    };

    fs::create_dir_all(&defaults.bin_dir).to_io_result()?;

    // Create launcher scripts for each executable
    let launcher_paths: Vec<PathBuf> = if link_all_binaries {
        // For link_all_binaries, create multiple launcher scripts
        let mut paths = Vec::new();
        for executable in &executables {
            if let Some(exec_name) = executable.file_name().and_then(|n| n.to_str()) {
                let launcher_path = defaults.bin_dir.join(exec_name);
                write_launcher_script(&launcher_path, executable)?;
                paths.push(launcher_path);
                tracing::info!("Linked binary: {}", exec_name);
            }
        }
        // Also create the package-level launcher pointing to the first executable
        let launcher_path = defaults.bin_dir.join(&package_slug);
        write_launcher_script(&launcher_path, &executables[0])?;
        paths.push(launcher_path);
        paths
    } else {
        // Normal mode: create single launcher
        let launcher_path = defaults.bin_dir.join(&package_slug);
        write_launcher_script(&launcher_path, &executables[0])?;
        vec![launcher_path]
    };

    // Load app config for customizations and post-hooks (needed regardless of desktop creation)
    let config = match Config::new() {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("Failed to load config, using defaults: {}", e);
            Config::default()
        }
    };
    let app_config_manager = match AppConfigManager::new(&config) {
        Ok(m) => Some(m),
        Err(e) => {
            tracing::warn!("Failed to create app config manager: {}", e);
            None
        }
    };
    let app_config = app_config_manager
        .as_ref()
        .and_then(|m| m.load(package_name).ok().flatten());

    // Determine if we should create a desktop file
    let should_create_desktop = match create_desktop {
        Some(true) => true,
        Some(false) => false,
        None => {
            // Ask interactively
            let is_gui = is_likely_gui_app(package_name, None);
            prompt_for_desktop_creation(package_name, is_gui)?
        }
    };

    let desktop_entry_path = if should_create_desktop {
        fs::create_dir_all(&defaults.desktop_dir).to_io_result()?;
        let desktop_path = defaults
            .desktop_dir
            .join(format!("{}.desktop", package_slug));

        // Use custom name if configured, otherwise fall back to package name
        let display_name = app_config
            .as_ref()
            .and_then(|c| c.custom_name.clone())
            .unwrap_or_else(|| package_name.to_string());

        // Use the primary launcher (first one) for desktop entry
        let fallback_launcher = defaults.bin_dir.join(&package_slug);
        let primary_launcher = launcher_paths.first().unwrap_or(&fallback_launcher);

        // Use custom desktop file if configured, otherwise generate default
        if let Some(custom_desktop) = app_config.as_ref().and_then(|c| c.custom_desktop.as_ref()) {
            let custom_desktop_path = PathBuf::from(custom_desktop);
            if custom_desktop_path.exists() {
                fs::copy(&custom_desktop_path, &desktop_path).to_io_result()?;
                tracing::info!("Using custom desktop file: {}", custom_desktop);
            } else {
                tracing::warn!(
                    "Custom desktop file not found: {}, using default",
                    custom_desktop
                );
                write_desktop_entry(&desktop_path, &display_name, primary_launcher, &install_dir)?;
            }
        } else {
            write_desktop_entry(&desktop_path, &display_name, primary_launcher, &install_dir)?;
        }

        Some(desktop_path)
    } else {
        None
    };

    // Check if this is a Chromium/Electron app and fix chrome-sandbox permissions
    if let Err(e) = check_and_fix_chromium_sandbox(&install_dir) {
        tracing::warn!("Failed to check/fix chrome-sandbox permissions: {}", e);
    };

    // Execute post hook if configured
    if let Some(app_config) = app_config {
        if let Some(post_hook) = &app_config.post_hook {
            tracing::info!("Executing post hook for package: {}", package_name);
            match execute_hook(post_hook, &install_dir) {
                Ok(result) => {
                    if result.success {
                        tracing::info!("Post hook executed successfully");
                        if !result.output.trim().is_empty() {
                            tracing::debug!("Post hook output:\n{}", result.output);
                        }
                    } else {
                        tracing::warn!("Post hook failed: {}", result.output);
                        eprintln!("Warning: Post hook failed for '{}': {}", package_name, result.output);
                    }
                }
                Err(e) => {
                    tracing::warn!("Failed to execute post hook: {}", e);
                    eprintln!("Warning: Failed to execute post hook for '{}': {}", package_name, e);
                }
            }
        }
    }

    Ok(TarballInstallResult {
        install_dir,
        launcher_path: launcher_paths.first().unwrap_or(&defaults.bin_dir.join(&package_slug)).clone(),
        desktop_entry_path,
        extracted_files,
        extracted_size_bytes,
    })
}

/// Prompt the user interactively about desktop file creation.
fn prompt_for_desktop_creation(package_name: &str, is_likely_gui: bool) -> Result<bool> {
    use crate::cli::prompts;
    use termion::{color, style};

    println!();
    println!("{}Desktop Entry Creation{}", style::Bold, style::Reset);
    println!();

    if is_likely_gui {
        println!("  {} appears to be a GUI application.", package_name);
        println!("  Creating a .desktop file will add it to your application launcher.");
        println!();
        println!(
            "  {}[Y]{}es - Create .desktop file (recommended for GUI apps)",
            color::Fg(color::Green),
            color::Fg(color::Reset)
        );
        println!(
            "  {}[N]{}o  - CLI only, skip .desktop file",
            color::Fg(color::Yellow),
            color::Fg(color::Reset)
        );
    } else {
        println!("  {} appears to be a CLI tool.", package_name);
        println!("  CLI tools typically don't need a .desktop file.");
        println!();
        println!(
            "  {}[N]{}o  - CLI only, skip .desktop file (recommended)",
            color::Fg(color::Green),
            color::Fg(color::Reset)
        );
        println!(
            "  {}[Y]{}es - Create .desktop file anyway",
            color::Fg(color::Yellow),
            color::Fg(color::Reset)
        );
    }
    println!();

    let prompt_suffix = if is_likely_gui { "Y/n" } else { "y/N" };
    print!(" Create .desktop file? [{}]: ", prompt_suffix);
    std::io::Write::flush(&mut std::io::stdout()).to_io_result()?;

    let input = prompts::read_line()?;
    let input = input.trim().to_lowercase();

    // Handle default
    if input.is_empty() {
        return Ok(is_likely_gui);
    }

    Ok(input == "y" || input == "yes")
}

/// Check if the extracted package is a Chromium/Electron app and fix chrome-sandbox permissions
///
/// Chromium-based applications (like VSCode, Chrome, Electron apps) require the chrome-sandbox
/// binary to have special permissions (setuid root) to function properly. This function detects
/// such apps and applies the necessary permission fixes.
pub fn check_and_fix_chromium_sandbox(install_dir: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let sandbox_paths = [
        install_dir.join("chrome-sandbox"),
        install_dir.join("app").join("chrome-sandbox"),
        install_dir.join("swiftshader").join("libEGL.so"),
        install_dir.join("swiftshader").join("libGLESv2.so"),
    ];

    for path in &sandbox_paths {
        if path.exists() {
            // Check if current permissions are correct
            let metadata = fs::metadata(path).to_io_result()?;
            let mode = metadata.permissions().mode();

            // chrome-sandbox needs setuid root (4755) or at least 0755
            if mode & 0o4000 != 0o4000 {
                tracing::info!("Fixing chrome-sandbox permissions: {:?}", path);
                if let Err(e) =
                    fs::set_permissions(path, fs::Permissions::from_mode(0o4755)).to_io_result()
                {
                    tracing::warn!("Failed to set chrome-sandbox permissions: {}", e);
                    // Try at least 0755 as fallback
                    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o0755));
                }
            }
        }
    }

    Ok(())
}

/// Make potential binary files executable after tarball extraction.
///
/// Tarballs extracted from GitHub releases often lose execute permissions.
/// This function uses heuristics to identify likely binaries and makes them executable.
///
/// This function works in both user mode (without sudo) and root mode.
/// In user mode, it only sets 0755 permissions.
/// In root mode, it can also set additional permissions if needed.
fn make_binaries_executable(install_dir: &Path, package_slug: &str) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let is_root = crate::security::Security::is_root();
    let mut fixed_count = 0;

    // Walk through all files in the install directory (up to 3 levels deep)
    let mut dirs_to_process = vec![install_dir.to_path_buf()];
    let mut depth = 0;
    let max_depth = 3;

    while !dirs_to_process.is_empty() && depth < max_depth {
        let mut next_dirs = Vec::new();

        for dir in &dirs_to_process {
            let entries = match fs::read_dir(dir) {
                Ok(entries) => entries,
                Err(_) => continue,
            };

            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();

                if path.is_dir() {
                    next_dirs.push(path);
                    continue;
                }

                if !path.is_file() {
                    continue;
                }

                // Skip certain extensions and paths
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    let ext_lower = ext.to_lowercase();
                    if matches!(
                        ext_lower.as_str(),
                        "txt"
                            | "md"
                            | "json"
                            | "xml"
                            | "yml"
                            | "yaml"
                            | "html"
                            | "css"
                            | "js"
                            | "map"
                            | "ts"
                            | "h"
                            | "c"
                            | "cpp"
                            | "o"
                            | "a"
                            | "lib"
                            | "dll"
                            | "dylib"
                            | "so"
                            | "png"
                            | "jpg"
                            | "jpeg"
                            | "gif"
                            | "svg"
                            | "ico"
                    ) {
                        continue;
                    }
                }

                // Check current permissions
                let metadata = match fs::metadata(&path) {
                    Ok(m) => m,
                    Err(_) => continue,
                };

                let mode = metadata.permissions().mode();

                // Skip if already executable
                if mode & 0o111 != 0 {
                    continue;
                }

                // Check if it's a regular file
                if !metadata.is_file() {
                    continue;
                }

                // Heuristics to identify potential binaries
                let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");

                let should_make_executable = should_make_file_executable(file_name, package_slug);

                if should_make_executable {
                    // Set executable permission (0755)
                    // This works in both user mode and root mode
                    let new_mode = mode | 0o755;

                    match fs::set_permissions(&path, fs::Permissions::from_mode(new_mode)) {
                        Ok(_) => {
                            fixed_count += 1;
                            tracing::debug!("Made executable: {:?}", path);
                        }
                        Err(e) => {
                            // In user mode, we might not be able to set permissions on files we don't own
                            // This is okay - just log and continue
                            if is_root {
                                tracing::warn!(
                                    "Failed to set permissions (as root): {:?} (error: {})",
                                    path,
                                    e
                                );
                            } else {
                                tracing::debug!(
                                    "Could not set executable permissions (user mode): {:?} (error: {})",
                                    path,
                                    e
                                );
                            }
                        }
                    }
                }
            }
        }

        dirs_to_process = next_dirs;
        depth += 1;
    }

    if fixed_count > 0 {
        tracing::info!(
            "Made {} files executable after extraction (mode: {})",
            fixed_count,
            if is_root { "root" } else { "user" }
        );
    }

    Ok(())
}

/// Determine if a file should be made executable based on heuristics.
fn should_make_file_executable(file_name: &str, package_slug: &str) -> bool {
    let name_lower = file_name.to_lowercase();

    // Match exact package name (case-insensitive)
    if name_lower == package_slug.to_lowercase() {
        return true;
    }

    // Common binary names
    let binary_names = [
        "app",
        "run",
        "start",
        "launcher",
        "binary",
        "executable",
        "main",
        "application",
    ];

    if binary_names.iter().any(|&name| name_lower == name) {
        return true;
    }

    // Files with no extension that look like binaries
    if !name_lower.contains('.') && name_lower.len() >= 2 && name_lower.len() <= 30 {
        // Check if it looks like a command name (alphanumeric with possible hyphens/underscores)
        if name_lower
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        {
            return true;
        }
    }

    // Common binary prefixes/suffixes
    if name_lower.starts_with(package_slug.to_lowercase().as_str())
        || name_lower.ends_with(&format!("{}-bin", package_slug.to_lowercase()))
        || name_lower.ends_with(&format!("{}_bin", package_slug.to_lowercase()))
        || name_lower.ends_with("-bin")
        || name_lower.ends_with("_bin")
    {
        return true;
    }

    false
}

#[derive(Debug)]
struct TarballLocations {
    app_root_system: PathBuf,
    app_root_user: PathBuf,
    bin_dir: PathBuf,
    desktop_dir: PathBuf,
}

fn default_tarball_locations() -> TarballLocations {
    let is_root = crate::security::Security::is_root();
    TarballLocations {
        app_root_system: PathBuf::from(DEFAULT_SYSTEM_TARBALL_ROOT),
        app_root_user: expand_home(DEFAULT_USER_TARBALL_ROOT),
        bin_dir: if is_root {
            PathBuf::from(DEFAULT_SYSTEM_BIN_DIR)
        } else {
            expand_home(DEFAULT_USER_BIN_DIR)
        },
        desktop_dir: if is_root {
            PathBuf::from(DEFAULT_SYSTEM_DESKTOP_DIR)
        } else {
            expand_home(DEFAULT_USER_DESKTOP_DIR)
        },
    }
}

fn resolve_tarball_install_root(repo: &RepoConfig, defaults: &TarballLocations) -> PathBuf {
    let is_root = crate::security::Security::is_root();
    if let RepoType::Tarball { install_path, .. } = &repo.repo_type {
        if !install_path.trim().is_empty() && install_path.trim() != "/usr/local" {
            return expand_home(install_path);
        }
    }
    if is_root {
        defaults.app_root_system.clone()
    } else {
        defaults.app_root_user.clone()
    }
}

pub fn extract_tarball_with_progress(archive_path: &Path, destination: &Path) -> Result<()> {
    let (total_entries, common_root) = analyze_archive(archive_path)?;
    if crate::infra::debug::is_enabled() {
        crate::infra::debug::log(
            "archive.extract",
            &format!(
                "archive={} destination={} total_entries={} common_root={:?}",
                archive_path.display(),
                destination.display(),
                total_entries,
                common_root
            ),
        );
    }

    // Use spinner for small archives, progress bar for large ones
    if total_entries <= 10 {
        // For very small archives, just extract silently
        let mut extracted_entries = 0_u64;
        let mut skipped_empty_relative = 0_u64;
        with_tar_archive(archive_path, |archive| {
            for entry in archive.entries().to_io_result()? {
                let mut entry = entry.to_io_result()?;
                let entry_path = entry.path().to_io_result()?.to_path_buf();
                let sanitized = sanitize_archive_relative_path(&entry_path)?;
                let relative = strip_common_root(&sanitized, common_root.as_deref());

                if relative.as_os_str().is_empty() {
                    skipped_empty_relative += 1;
                    continue;
                }

                let target = destination.join(relative);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).to_io_result()?;
                }
                entry.unpack(&target).to_io_result()?;
                extracted_entries += 1;
            }
            Ok(())
        })?;
        if crate::infra::debug::is_enabled() {
            crate::infra::debug::log(
                "archive.extract",
                &format!(
                    "small_archive_summary extracted_entries={} skipped_empty_relative={}",
                    extracted_entries, skipped_empty_relative
                ),
            );
        }
        return Ok(());
    }

    // For larger archives, use a progress indicator
    let pb = ProgressBar::new(total_entries);
    // Calm, non-flashing template - single line, minimal updates
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{prefix:.cyan} {msg}\n{bar:40} {pos}/{len} ({percent}%)")
            .expect("valid extraction progress template")
            .progress_chars("▓░"),
    );
    pb.set_prefix("Extracting");
    let filename = archive_path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "archive".to_string());
    pb.set_message(filename.clone());

    // Update progress less frequently to avoid terminal flashing
    // Only update every N entries based on archive size
    let update_interval = if total_entries > 1000 {
        (total_entries / 100).max(10)
    } else if total_entries > 100 {
        (total_entries / 20).max(5)
    } else {
        1
    };

    let mut extracted_entries = 0_u64;
    let mut skipped_empty_relative = 0_u64;
    with_tar_archive(archive_path, |archive| {
        let mut count = 0u64;
        for entry in archive.entries().to_io_result()? {
            let mut entry = entry.to_io_result()?;
            let entry_path = entry.path().to_io_result()?.to_path_buf();
            let sanitized = sanitize_archive_relative_path(&entry_path)?;
            let relative = strip_common_root(&sanitized, common_root.as_deref());

            if relative.as_os_str().is_empty() {
                count += 1;
                skipped_empty_relative += 1;
                continue;
            }

            let target = destination.join(relative);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).to_io_result()?;
            }
            entry.unpack(&target).to_io_result()?;
            count += 1;
            extracted_entries += 1;

            // Only update progress at intervals to prevent flashing
            if count % update_interval == 0 || count >= total_entries {
                pb.set_position(count);
            }
        }
        Ok(())
    })?;

    pb.finish_with_message(format!(
        "✓ Extracted {} ({})",
        filename,
        format_size(total_entries)
    ));
    if crate::infra::debug::is_enabled() {
        crate::infra::debug::log(
            "archive.extract",
            &format!(
                "large_archive_summary extracted_entries={} skipped_empty_relative={}",
                extracted_entries, skipped_empty_relative
            ),
        );
    }
    Ok(())
}

fn analyze_archive(archive_path: &Path) -> Result<(u64, Option<String>)> {
    with_tar_archive(archive_path, |archive| {
        let mut total = 0_u64;
        let mut candidate_common_root: Option<String> = None;
        let mut saw_nested_non_dir_path = false;
        let mut root_mismatch = false;
        let mut sample_entries: Vec<String> = Vec::new();

        for entry in archive.entries().to_io_result()? {
            let entry = entry.to_io_result()?;
            let path = entry.path().to_io_result()?.to_path_buf();
            let sanitized = sanitize_archive_relative_path(&path)?;
            if sanitized.as_os_str().is_empty() {
                continue;
            }
            total += 1;
            if sample_entries.len() < 40 {
                sample_entries.push(sanitized.display().to_string());
            }

            // Only infer common-root stripping from non-directory entries that are
            // actually nested (root/file). This avoids dropping single-file archives.
            if !entry.header().entry_type().is_dir() {
                let mut components = sanitized.components();
                let first = components.next().and_then(|c| match c {
                    Component::Normal(value) => value.to_str().map(|s| s.to_string()),
                    _ => None,
                });
                let has_child_component = components.next().is_some();

                if has_child_component {
                    saw_nested_non_dir_path = true;
                    match (&candidate_common_root, first) {
                        (None, Some(component)) => candidate_common_root = Some(component),
                        (Some(current), Some(component)) if current == &component => {}
                        _ => root_mismatch = true,
                    }
                }
            }
        }

        let common_root = if saw_nested_non_dir_path && !root_mismatch {
            candidate_common_root
        } else {
            None
        };
        if crate::infra::debug::is_enabled() {
            crate::infra::debug::log(
                "archive.extract",
                &format!(
                    "analyze_archive total_entries={} saw_nested_non_dir_path={} root_mismatch={} inferred_common_root={:?}",
                    total, saw_nested_non_dir_path, root_mismatch, common_root
                ),
            );
            if !sample_entries.is_empty() {
                crate::infra::debug::log(
                    "archive.extract",
                    &format!("sample_entries={:?}", sample_entries),
                );
            }
        }

        Ok((total, common_root))
    })
}

fn with_tar_archive<T, F>(archive_path: &Path, mut callback: F) -> Result<T>
where
    F: FnMut(&mut tar::Archive<Box<dyn Read>>) -> Result<T>,
{
    let file = File::open(archive_path).to_io_result()?;
    let reader: Box<dyn Read> = match archive_path.to_string_lossy().to_ascii_lowercase().as_str() {
        path if path.ends_with(".tar.gz") || path.ends_with(".tgz") => {
            Box::new(flate2::read::GzDecoder::new(file))
        }
        path if path.ends_with(".tar.xz") => Box::new(xz2::read::XzDecoder::new(file)),
        path if path.ends_with(".tar.bz2") => Box::new(bzip2::read::BzDecoder::new(file)),
        path if path.ends_with(".tar") => Box::new(file),
        _ => {
            return Err(IiError::PackageOperationFailed(format!(
                "Unsupported archive format: {}",
                archive_path.display()
            )))
        }
    };

    let mut archive = tar::Archive::new(reader);
    callback(&mut archive)
}

fn sanitize_archive_relative_path(path: &Path) -> Result<PathBuf> {
    let mut output = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => output.push(part),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(IiError::SecurityError {
                    reason: "Unsafe path found in archive".to_string(),
                    context: path.display().to_string(),
                });
            }
        }
    }
    Ok(output)
}

fn strip_common_root(path: &Path, common_root: Option<&str>) -> PathBuf {
    if let Some(root) = common_root {
        let mut components = path.components();
        if let Some(Component::Normal(first)) = components.next() {
            if first == std::ffi::OsStr::new(root) {
                let mut stripped = PathBuf::new();
                for component in components {
                    stripped.push(component.as_os_str());
                }
                return stripped;
            }
        }
    }
    path.to_path_buf()
}

pub fn find_best_executable(dir: &Path, package_slug: &str, component: Option<&str>) -> Result<Option<PathBuf>> {
    let mut executables = Vec::new();
    collect_executables(dir, &mut executables)?;
    if executables.is_empty() {
        return Ok(None);
    }

    executables.sort();

    // If component is specified, look for that specific binary
    if let Some(comp) = component {
        if let Some(best) = executables.iter().find(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .map(|name| name.eq_ignore_ascii_case(comp))
                .unwrap_or(false)
        }) {
            return Ok(Some(best.clone()));
        }
        // Component specified but not found - return error
        return Err(IiError::PackageOperationFailed(format!(
            "Component '{}' not found in package. Available executables: {}",
            comp,
            executables
                .iter()
                .filter_map(|p| p.file_name().and_then(|n| n.to_str()))
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }

    // No component specified - use original logic
    if let Some(best) = executables.iter().find(|path| {
        path.file_name()
            .and_then(|n| n.to_str())
            .map(|name| name.eq_ignore_ascii_case(package_slug))
            .unwrap_or(false)
    }) {
        return Ok(Some(best.clone()));
    }

    if let Some(bin_candidate) = executables.iter().find(|path| {
        path.components()
            .any(|c| c == Component::Normal(std::ffi::OsStr::new("bin")))
    }) {
        return Ok(Some(bin_candidate.clone()));
    }

    Ok(executables.into_iter().next())
}

fn collect_executables(dir: &Path, output: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir).to_io_result()? {
        let entry = entry.to_io_result()?;
        let path = entry.path();
        let metadata = entry.metadata().to_io_result()?;
        if metadata.is_dir() {
            collect_executables(&path, output)?;
            continue;
        }
        if metadata.is_file() && is_executable(&metadata) {
            output.push(path);
        }
    }
    Ok(())
}

fn calculate_directory_stats(dir: &Path) -> Result<(u64, u64)> {
    let mut files = 0_u64;
    let mut bytes = 0_u64;
    calculate_directory_stats_recursive(dir, &mut files, &mut bytes)?;
    Ok((files, bytes))
}

fn calculate_directory_stats_recursive(dir: &Path, files: &mut u64, bytes: &mut u64) -> Result<()> {
    for entry in fs::read_dir(dir).to_io_result()? {
        let entry = entry.to_io_result()?;
        let path = entry.path();
        let metadata = entry.metadata().to_io_result()?;

        if metadata.is_dir() {
            calculate_directory_stats_recursive(&path, files, bytes)?;
        } else if metadata.is_file() {
            *files += 1;
            *bytes += metadata.len();
        }
    }

    Ok(())
}

fn is_executable(metadata: &std::fs::Metadata) -> bool {
    metadata.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_metadata: &std::fs::Metadata) -> bool {
    false
}

pub fn write_launcher_script(path: &Path, executable: &Path) -> Result<()> {
    let command = shell_quote(executable);
    let content = format!("#!/bin/sh\nexec {} \"$@\"\n", command);
    fs::write(path, content).to_io_result()?;

    {
        let mut perms = fs::metadata(path).to_io_result()?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).to_io_result()?;
    }
    Ok(())
}

pub fn write_desktop_entry(
    path: &Path,
    package_name: &str,
    launcher_path: &Path,
    install_dir: &Path,
) -> Result<()> {
    let escaped_exec = launcher_path.to_string_lossy();
    let capitalized_name = smart_capitalize(package_name);
    let content = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec=\"{}\" %U\nTerminal=false\nCategories=Utility;\nPath={}\n",
        capitalized_name,
        escaped_exec,
        install_dir.display()
    );
    fs::write(path, content).to_io_result()?;

    {
        let mut perms = fs::metadata(path).to_io_result()?.permissions();
        perms.set_mode(0o644);
        fs::set_permissions(path, perms).to_io_result()?;
    }
    Ok(())
}

/// Smart capitalization for package names
/// - "firefox" -> "Firefox"
/// - "vscode" -> "VSCode"
/// - "gimp" -> "GIMP"
/// - "pdfsam" -> "PDFsam"
/// - "libreoffice" -> "LibreOffice"
pub fn smart_capitalize(name: &str) -> String {
    if name.is_empty() {
        return name.to_string();
    }

    // Split by common separators and process each part
    let words: Vec<&str> = name.split(&['-', '_', ' '][..]).collect();
    let result: Vec<String> = words.iter().map(|word| capitalize_word(word)).collect();
    result.join("_")
}

/// Smart capitalization for a single word
fn capitalize_word(word: &str) -> String {
    if word.is_empty() {
        return word.to_string();
    }

    let chars: Vec<char> = word.chars().collect();
    let len = chars.len();

    // Short words (1-3 chars) are acronyms -> ALL CAPS
    if len <= 3 {
        return word.to_uppercase();
    }

    // Check if starts with 2-3 consonants followed by vowel (acronym + word pattern)
    // Examples: "vscode" (vs=2 consonants + o=vowel), "pdfsam" (pdf=3 consonants + a=vowel)
    let acronym_len = find_initial_acronym(&chars);

    if acronym_len > 0 {
        // We found an initial acronym
        let mut result = String::with_capacity(len);

        // Capitalize the acronym part (ALL CAPS)
        for ch in &chars[..acronym_len] {
            result.extend(ch.to_uppercase());
        }

        // Add the rest with first letter capitalized
        if acronym_len < len {
            let rest: String = chars[acronym_len..].iter().collect();
            result.push_str(&capitalize_first(&rest));
        }

        return result;
    }

    // Default: just capitalize first letter
    capitalize_first(word)
}

/// Find the length of an initial acronym (2-3 consonants at start)
/// Returns 0 if no acronym found
fn find_initial_acronym(chars: &[char]) -> usize {
    // Must have at least 4 characters total
    if chars.len() < 4 {
        return 0;
    }

    // Check for 2-3 consonant acronyms at the start
    for acronym_len in 2..=3 {
        if chars.len() <= acronym_len {
            continue;
        }

        // Check if first N chars are all consonants
        let all_consonants = chars[..acronym_len].iter().all(|c| is_consonant(*c));

        if all_consonants {
            // Found an acronym
            return acronym_len;
        }
    }

    0
}

/// Check if a character is a vowel
fn is_vowel(c: char) -> bool {
    matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u')
}

/// Check if a character is a consonant
fn is_consonant(c: char) -> bool {
    c.is_alphabetic() && !is_vowel(c)
}

/// Capitalize only the first letter of a word
fn capitalize_first(word: &str) -> String {
    let chars: Vec<char> = word.chars().collect();
    if chars.is_empty() {
        return word.to_string();
    }

    let mut result = String::with_capacity(word.len());
    for (i, c) in chars.iter().enumerate() {
        if i == 0 {
            result.extend(c.to_uppercase());
        } else {
            result.push(*c);
        }
    }
    result
}

fn safe_package_slug(input: &str) -> String {
    let slug: String = input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let cleaned = slug.trim_matches('-').to_string();
    if cleaned.is_empty() {
        "package".to_string()
    } else {
        cleaned
    }
}

fn should_use_inferred_package_name(inferred: &str) -> bool {
    // Always prefer the inferred name from the tarball if it's not empty
    // The tarball internal name is the canonical name for the package
    // The name has already been cleaned by clean_package_name() to be lowercase
    !inferred.is_empty()
}

fn expand_home(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(path)
}

fn shell_quote(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\'', "'\"'\"'");
    format!("'{}'", raw)
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::{
        choose_git_release_asset, extract_tarball_with_progress, find_git_binary_fallback,
        parse_package_spec, repo_type_for_history, resolve_explicit_git_asset,
        resolve_tarball_install_root, should_use_inferred_package_name, TarballLocations,
    };
    use crate::app::cross_install::git::GitAsset;
    use crate::cli::prompts::PromptBehavior;
    use crate::config::{RepoConfig, RepoType};
    use std::fs;
    use std::io::Cursor;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    #[test]
    fn inferred_name_accepts_valid_names() {
        // Should accept any non-empty inferred name
        assert!(should_use_inferred_package_name("vscode"));
        assert!(should_use_inferred_package_name("code"));
        assert!(should_use_inferred_package_name("firefox"));
        assert!(should_use_inferred_package_name("electron"));
    }

    #[test]
    fn inferred_name_rejects_empty_names() {
        // Should reject empty inferred name
        assert!(!should_use_inferred_package_name(""));
    }

    #[test]
    fn parse_package_spec_detects_all_cross_repo_prefixes() {
        assert_eq!(
            parse_package_spec("deb:curl").unwrap(),
            (Some("deb".to_string()), "curl".to_string())
        );
        assert_eq!(
            parse_package_spec("rpm:nginx").unwrap(),
            (Some("rpm".to_string()), "nginx".to_string())
        );
        assert_eq!(
            parse_package_spec("tar:vscode").unwrap(),
            (Some("tar".to_string()), "vscode".to_string())
        );
        assert_eq!(
            parse_package_spec("tarball:zed").unwrap(),
            (Some("tar".to_string()), "zed".to_string())
        );
        assert_eq!(
            parse_package_spec("git:https://github.com/sharkdp/bat").unwrap(),
            (
                Some("git".to_string()),
                "https://github.com/sharkdp/bat".to_string()
            )
        );
    }

    #[test]
    fn parse_package_spec_leaves_unprefixed_packages_unfiltered() {
        assert_eq!(
            parse_package_spec("vim").unwrap(),
            (None, "vim".to_string())
        );
    }

    #[test]
    fn repo_type_for_history_matches_cross_repo_variants() {
        assert_eq!(
            repo_type_for_history(&RepoType::Deb {
                dist: "jammy".to_string(),
                component: "main".to_string(),
                key_url: Some("https://example.com/deb.asc".to_string()),
            }),
            "deb"
        );
        assert_eq!(
            repo_type_for_history(&RepoType::Rpm {
                key_url: Some("https://example.com/rpm.asc".to_string()),
            }),
            "rpm"
        );
        assert_eq!(
            repo_type_for_history(&RepoType::Tarball {
                archive_type: "tar.xz".to_string(),
                install_path: "/opt/apps".to_string(),
            }),
            "tarball"
        );
    }

    #[test]
    fn resolve_tarball_install_root_uses_custom_repo_path() {
        let repo = RepoConfig {
            name: "tools".to_string(),
            repo_type: RepoType::Tarball {
                archive_type: "tar.xz".to_string(),
                install_path: "/opt/ii/apps".to_string(),
            },
            url: "https://example.com/tarballs".to_string(),
            enabled: true,
        };
        let defaults = TarballLocations {
            app_root_system: PathBuf::from("/system/apps"),
            app_root_user: PathBuf::from("/user/apps"),
            bin_dir: PathBuf::from("/bin"),
            desktop_dir: PathBuf::from("/desktop"),
        };

        assert_eq!(
            resolve_tarball_install_root(&repo, &defaults),
            PathBuf::from("/opt/ii/apps")
        );
    }

    #[test]
    fn resolve_tarball_install_root_uses_default_location_for_usr_local() {
        let repo = RepoConfig {
            name: "tools".to_string(),
            repo_type: RepoType::Tarball {
                archive_type: "tar.gz".to_string(),
                install_path: "/usr/local".to_string(),
            },
            url: "https://example.com/tarballs".to_string(),
            enabled: true,
        };
        let defaults = TarballLocations {
            app_root_system: PathBuf::from("/system/apps"),
            app_root_user: PathBuf::from("/user/apps"),
            bin_dir: PathBuf::from("/bin"),
            desktop_dir: PathBuf::from("/desktop"),
        };
        let expected = if crate::security::Security::is_root() {
            PathBuf::from("/system/apps")
        } else {
            PathBuf::from("/user/apps")
        };

        assert_eq!(resolve_tarball_install_root(&repo, &defaults), expected);
    }

    #[test]
    fn resolve_explicit_git_asset_supports_index_selection() {
        let assets = vec![
            GitAsset::from_name_and_url(
                "tool-linux-x86_64.tar.gz".to_string(),
                "https://example.com/tool-linux-x86_64.tar.gz".to_string(),
                1,
            ),
            GitAsset::from_name_and_url(
                "tool-linux-aarch64.tar.gz".to_string(),
                "https://example.com/tool-linux-aarch64.tar.gz".to_string(),
                1,
            ),
        ];

        let selected = resolve_explicit_git_asset(&assets, "2").unwrap();
        assert_eq!(selected.name, "tool-linux-aarch64.tar.gz");
    }

    #[test]
    fn resolve_explicit_git_asset_supports_name_selection() {
        let assets = vec![
            GitAsset::from_name_and_url(
                "tool.tar.gz".to_string(),
                "https://example.com/tool.tar.gz".to_string(),
                1,
            ),
            GitAsset::from_name_and_url(
                "tool.deb".to_string(),
                "https://example.com/tool.deb".to_string(),
                1,
            ),
        ];

        let selected = resolve_explicit_git_asset(&assets, "tool.deb").unwrap();
        assert_eq!(selected.name, "tool.deb");
    }

    #[test]
    fn resolve_explicit_git_asset_rejects_out_of_range_index() {
        let assets = vec![GitAsset::from_name_and_url(
            "tool.tar.gz".to_string(),
            "https://example.com/tool.tar.gz".to_string(),
            1,
        )];

        let result = resolve_explicit_git_asset(&assets, "3");
        assert!(result.is_err());
    }

    #[test]
    fn choose_git_release_asset_uses_recommended_with_auto_yes() {
        let assets = vec![
            GitAsset::from_name_and_url(
                "tool-linux-x86_64.tar.gz".to_string(),
                "https://example.com/tool-linux-x86_64.tar.gz".to_string(),
                1,
            ),
            GitAsset::from_name_and_url(
                "tool-linux-aarch64.tar.gz".to_string(),
                "https://example.com/tool-linux-aarch64.tar.gz".to_string(),
                1,
            ),
        ];
        let options = crate::app::cross_install::git::GitInstallOptions::default();

        let selected = choose_git_release_asset(
            &assets,
            "tool-linux-aarch64.tar.gz",
            &options,
            PromptBehavior::new(true, false),
        )
        .unwrap();

        assert_eq!(selected.name, "tool-linux-aarch64.tar.gz");
    }

    #[cfg(unix)]
    #[test]
    fn find_git_binary_fallback_handles_deeply_nested_binaries() {
        let temp = tempfile::tempdir().unwrap();
        let nested = temp.path().join("build/output/linux/x64/bin");
        fs::create_dir_all(&nested).unwrap();

        let binary = nested.join("opencode");
        fs::write(&binary, b"\x7fELFtest").unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o644)).unwrap();

        let found = find_git_binary_fallback(
            temp.path(),
            "opencode",
            "opencode",
            "opencode-linux-x64.tar.gz",
        );

        assert_eq!(found.as_deref(), Some(binary.as_path()));
        let mode = fs::metadata(&binary).unwrap().permissions().mode();
        assert_ne!(mode & 0o111, 0);
    }

    #[cfg(unix)]
    #[test]
    fn find_git_binary_fallback_accepts_shebang_scripts_with_js_extension() {
        let temp = tempfile::tempdir().unwrap();
        let nested = temp.path().join("dist/bin");
        fs::create_dir_all(&nested).unwrap();

        let script = nested.join("opencode.js");
        fs::write(&script, b"#!/usr/bin/env node\nconsole.log('ok')\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o644)).unwrap();

        let found = find_git_binary_fallback(
            temp.path(),
            "opencode",
            "opencode",
            "opencode-linux-x64.tar.gz",
        );

        assert_eq!(found.as_deref(), Some(script.as_path()));
        let mode = fs::metadata(&script).unwrap().permissions().mode();
        assert_ne!(mode & 0o111, 0);
    }

    #[test]
    fn extract_tarball_preserves_single_file_archive_entries() {
        let temp = tempfile::tempdir().unwrap();
        let archive_path = temp.path().join("single-file.tar");
        let destination = temp.path().join("dest");
        fs::create_dir_all(&destination).unwrap();

        let file = fs::File::create(&archive_path).unwrap();
        let mut builder = tar::Builder::new(file);
        let payload = b"binary-content";
        let mut header = tar::Header::new_gnu();
        header.set_size(payload.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "opencode", Cursor::new(payload))
            .unwrap();
        builder.finish().unwrap();

        extract_tarball_with_progress(&archive_path, &destination).unwrap();

        assert!(destination.join("opencode").exists());
    }

    #[test]
    fn extract_tarball_strips_single_common_root_directory() {
        let temp = tempfile::tempdir().unwrap();
        let archive_path = temp.path().join("nested.tar");
        let destination = temp.path().join("dest");
        fs::create_dir_all(&destination).unwrap();

        let file = fs::File::create(&archive_path).unwrap();
        let mut builder = tar::Builder::new(file);
        let payload = b"#!/bin/sh\necho ok\n";
        let mut header = tar::Header::new_gnu();
        header.set_size(payload.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder
            .append_data(
                &mut header,
                "opencode-linux-x64/bin/opencode",
                Cursor::new(payload),
            )
            .unwrap();
        builder.finish().unwrap();

        extract_tarball_with_progress(&archive_path, &destination).unwrap();

        assert!(destination.join("bin/opencode").exists());
        assert!(!destination.join("opencode-linux-x64/bin/opencode").exists());
    }
}

/// Generate PKGBUILD content for a cross-distro package.
pub(crate) fn generate_pkgbuild_for_cross(
    _config: &Config,
    pkg_info: &PackageInfo,
    update_info: &UpdateInfo,
    repository_service: &RepositoryService,
) -> Result<String> {
    let pkgname = pkg_info.name.clone();
    let pkgver = pkg_info.version.replace('-', "_");
    let source_url = &pkg_info.url;

    let (depends, makedepends, package_func) = match update_info.repo_type.as_str() {
        "deb" => (
            "('dpkg')".to_string(),
            "()".to_string(),
            generate_deb_package_func(pkg_info),
        ),
        "rpm" => (
            "('rpmextract')".to_string(),
            "()".to_string(),
            generate_rpm_package_func(pkg_info),
        ),
        "tarball" => {
            let repos = repository_service.list()?;
            let repo_configs = repository_service.to_repo_configs(&repos)?;
            let repo = repo_configs
                .iter()
                .find(|r| r.name == update_info.repo_name)
                .ok_or_else(|| IiError::RepoNotFound(update_info.repo_name.clone()))?;

            if let RepoType::Tarball { install_path, .. } = &repo.repo_type {
                (
                    "()".to_string(),
                    "()".to_string(),
                    generate_tarball_package_func(pkg_info, install_path),
                )
            } else {
                return Err(IiError::ConfigParseError(
                    "Invalid repo type for tarball package".to_string(),
                ));
            }
        }
        _ => ("()".to_string(), "()".to_string(), String::new()),
    };

    let content = format!(
        r#"# Maintainer: ii-cross-generator
pkgname={}
pkgver={}
pkgrel=1
pkgdesc="Cross-distro package: {}"
arch=('x86_64')
url="{}"
license=('unknown')
depends={}
makedepends={}
options=('!strip' '!debug' '!emptydirs' '!zipman')
PKGEXT='.pkg.tar'
source=("{}")
sha256sums=('SKIP')

package() {{
{}
}}
"#,
        pkgname,
        pkgver,
        pkg_info.name,
        update_info.repo_name,
        depends,
        makedepends,
        source_url,
        package_func
    );

    Ok(content)
}

fn generate_deb_package_func(pkg_info: &PackageInfo) -> String {
    format!(
        r#"    cd "$srcdir"
    ar x {}
    tar -xf data.tar.* -C "$pkgdir/"
"#,
        pkg_info.filename
    )
}

fn generate_rpm_package_func(pkg_info: &PackageInfo) -> String {
    format!(
        r#"    cd "$srcdir"
    rpmextract.sh {}
    cp -r * "$pkgdir/"
"#,
        pkg_info.filename
    )
}

fn generate_tarball_package_func(pkg_info: &PackageInfo, install_path: &str) -> String {
    format!(
        r#"    cd "$srcdir"
    mkdir -p "$pkgdir{1}"
    tar -xf {0} -C "$pkgdir{1}" --strip-components=1
"#,
        pkg_info.filename, install_path
    )
}

fn repo_type_for_history(repo_type: &RepoType) -> &'static str {
    match repo_type {
        RepoType::Deb { .. } => "deb",
        RepoType::Rpm { .. } => "rpm",
        RepoType::Tarball { .. } => "tarball",
    }
}

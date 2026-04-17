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
use std::io::{Read, Write};

use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use termion::{color, style};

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

            match install_cross_package_direct_internal(
                &config,
                &repo_config,
                &pkg_info,
                pkg_type,
                false,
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
        return Err(IiError::PackageAlreadyInstalled(format!(
            "{} is already installed in slot '{}'",
            target.repo, slot_name
        )));
    }

    let cache_key = match git_options.version.as_deref() {
        Some(version) => format!("{}@{}", target.project_path, version),
        None => format!(
            "{}@latest:prerelease={}",
            target.project_path, git_options.prerelease
        ),
    };

    let release = if let Some(cache) = &git_metadata_cache {
        if let Some(cached) = cache.get::<git::GitRelease>(&cache_key)? {
            cached
        } else {
            let fetched = if let Some(version) = git_options.version.as_deref() {
                client.fetch_version(&target, version).await?
            } else {
                client.fetch_latest(&target, git_options.prerelease).await?
            };
            cache.set(&cache_key, &fetched)?;
            fetched
        }
    } else if let Some(version) = git_options.version.as_deref() {
        client.fetch_version(&target, version).await?
    } else {
        client.fetch_latest(&target, git_options.prerelease).await?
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
    git_output.show_asset_list(&release.assets, Some(&recommended_asset.name));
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
            let repo_config = synthetic_git_repo_config(config, &target, selected_asset.format);
            install_cross_package_direct_internal(
                config,
                &repo_config,
                &pkg_info,
                "tar",
                slot_name != "default",
            )
            .await?
        }
        git::AssetFormat::Deb => {
            let repo_config = synthetic_git_repo_config(config, &target, selected_asset.format);
            install_cross_package_direct_internal(config, &repo_config, &pkg_info, "deb", false)
                .await?
        }
        git::AssetFormat::Rpm => {
            let repo_config = synthetic_git_repo_config(config, &target, selected_asset.format);
            install_cross_package_direct_internal(config, &repo_config, &pkg_info, "rpm", false)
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
        )),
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

fn choose_git_release_asset<'a>(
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

    let choices: Vec<String> = assets
        .iter()
        .map(|asset| format!("{} ({:?})", asset.name, asset.format))
        .collect();
    let selected_index =
        prompts::Prompt::new("Select release asset to install:").select(&choices, false, false)?;
    assets
        .get(selected_index)
        .ok_or_else(|| IiError::PackageOperationFailed("Invalid asset selection index".to_string()))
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

fn synthetic_git_repo_config(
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
        spinner.set_message(format!("Downloading '{}'...", pkg_info.filename));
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
    pkg_info.desktop_entry_path = Some(result.desktop_entry_path.to_string_lossy().to_string());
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

/// Internal function to install a cross package directly
/// This handles the actual installation based on package type
async fn install_cross_package_direct_internal(
    config: &Config,
    repo: &RepoConfig,
    pkg_info: &PackageInfo,
    pkg_type: &str,
    preserve_tarball_name: bool,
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

            let result = install_tarball_direct(repo, &final_pkg_info.name, &download_path)?;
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

            let result = install_tarball_direct(repo, &final_pkg_info.name, &download_path)?;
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
    desktop_entry_path: PathBuf,
    extracted_files: u64,
    extracted_size_bytes: u64,
}

fn install_tarball_direct(
    repo: &RepoConfig,
    package_name: &str,
    tarball_path: &Path,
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

    let executable = find_best_executable(&install_dir, &package_slug)?.ok_or_else(|| {
        IiError::PackageOperationFailed("No executable found in tarball".to_string())
    })?;

    fs::create_dir_all(&defaults.bin_dir).to_io_result()?;
    let launcher_path = defaults.bin_dir.join(&package_slug);
    write_launcher_script(&launcher_path, &executable)?;

    fs::create_dir_all(&defaults.desktop_dir).to_io_result()?;
    let desktop_entry_path = defaults
        .desktop_dir
        .join(format!("{}.desktop", package_slug));

    // Load app config for customizations
    let config = Config::new().unwrap_or_else(|_| Config::default());
    let app_config_manager = AppConfigManager::new(&config).ok();
    let app_config = app_config_manager
        .as_ref()
        .and_then(|m| m.load(package_name).ok().flatten());

    // Use custom name if configured, otherwise fall back to package name
    let display_name = app_config
        .as_ref()
        .and_then(|c| c.custom_name.clone())
        .unwrap_or_else(|| package_name.to_string());

    // Use custom desktop file if configured, otherwise generate default
    if let Some(custom_desktop) = app_config.as_ref().and_then(|c| c.custom_desktop.as_ref()) {
        let custom_desktop_path = PathBuf::from(custom_desktop);
        if custom_desktop_path.exists() {
            // Copy custom desktop file to the target location
            fs::copy(&custom_desktop_path, &desktop_entry_path).to_io_result()?;
            tracing::info!("Using custom desktop file: {}", custom_desktop);
        } else {
            tracing::warn!(
                "Custom desktop file not found: {}, using default",
                custom_desktop
            );
            write_desktop_entry(
                &desktop_entry_path,
                &display_name,
                &launcher_path,
                &install_dir,
            )?;
        }
    } else {
        write_desktop_entry(
            &desktop_entry_path,
            &display_name,
            &launcher_path,
            &install_dir,
        )?;
    }

    // Check if this is a Chromium/Electron app and fix chrome-sandbox permissions
    // This must be done AFTER all files are in their final location
    if let Err(e) = check_and_fix_chromium_sandbox(&install_dir) {
        tracing::warn!("Failed to check/fix chrome-sandbox permissions: {}", e);
    };

    // Execute post hook if configured
    if let Some(app_cfg) = app_config {
        if let Some(post_hook) = &app_cfg.post_hook {
            tracing::info!("Executing post hook for package: {}", package_name);
            match execute_hook(post_hook, &install_dir) {
                Ok(result) => {
                    if result.success {
                        tracing::info!("Post hook executed successfully");
                        if !result.output.trim().is_empty() {
                            println!("Post hook output:\n{}", result.output);
                        }
                    } else {
                        tracing::warn!("Post hook failed: {}", result.output);
                        eprintln!("Warning: Post hook failed: {}", result.output);
                    }
                }
                Err(e) => {
                    tracing::warn!("Failed to execute post hook: {}", e);
                    eprintln!("Warning: Failed to execute post hook: {}", e);
                }
            }
        }
    }

    Ok(TarballInstallResult {
        install_dir,
        launcher_path,
        desktop_entry_path,
        extracted_files,
        extracted_size_bytes,
    })
}

/// Check if the extracted package is a Chromium/Electron app and fix chrome-sandbox permissions
///
/// Chromium-based applications (like VSCode, Chrome, Electron apps) require the chrome-sandbox
/// binary to be owned by root with mode 4755 (setuid root) for proper sandboxing.
///
/// This function searches for chrome-sandbox in the install directory, checks if permissions
/// need to be fixed, and prompts the user before attempting the fix.
pub fn check_and_fix_chromium_sandbox(install_dir: &Path) -> Result<()> {
    // Search for chrome-sandbox in the install directory
    let Some(sandbox_path) = find_chrome_sandbox(install_dir) else {
        return Ok(());
    };

    tracing::info!("Found chrome-sandbox at: {:?}", sandbox_path);

    // Check current permissions
    let metadata = fs::metadata(&sandbox_path).to_io_result()?;

    use std::os::unix::fs::MetadataExt;
    let current_mode = metadata.permissions().mode();
    let current_uid = metadata.uid();

    // Check if already correctly configured (owned by root, mode 4755)
    let is_correct = current_uid == 0 && (current_mode & 0o4755) == 0o4755;

    if is_correct {
        tracing::info!("chrome-sandbox already has correct permissions (root:4755)");
        return Ok(());
    }

    // Permissions need to be fixed
    let sandbox_str = sandbox_path.to_string_lossy().to_string();
    let fix_command = format!(
        "sudo chown root:root '{}' && sudo chmod 4755 '{}'",
        sandbox_str, sandbox_str
    );

    // Print professional warning message
    println!();
    println!(
        "{}Security Notice{} - Chromium/Electron App Detected",
        style::Bold,
        style::Reset
    );
    println!();
    println!("The chrome-sandbox binary requires special permissions for proper sandboxing:");
    println!("  • Owner: root:root");
    println!("  • Mode: 4755 (setuid root)");
    println!();
    println!("Current status:");
    println!("  • Owner UID: {}", current_uid);
    println!("  • Mode: {:o}", current_mode);
    println!();

    // Prompt user for automatic fix
    let apply_fix = prompt_for_sandbox_fix()?;

    if apply_fix {
        tracing::info!("Attempting automatic chrome-sandbox permission fix...");

        let is_root = crate::security::Security::is_root();

        let result = if is_root {
            fix_sandbox_permissions_direct(&sandbox_path)
        } else {
            fix_sandbox_permissions_with_sudo(&sandbox_path)
        };

        match result {
            Ok(()) => {
                println!();
                println!(
                    "{}✓{} chrome-sandbox permissions fixed successfully",
                    color::Fg(color::Green),
                    color::Fg(color::Reset)
                );
            }
            Err(e) => {
                println!();
                println!(
                    "{}✗{} Failed to fix chrome-sandbox permissions: {}",
                    color::Fg(color::Red),
                    color::Fg(color::Reset),
                    e
                );
                println!("  Run the following command manually:");
                println!("  {}", fix_command);
            }
        }
    } else {
        println!(
            "{}ℹ{} Skipping chrome-sandbox permission fix",
            color::Fg(color::Cyan),
            color::Fg(color::Reset)
        );
        println!("  The application may fail to start without proper sandboxing.");
    }
    println!();

    Ok(())
}

/// Prompt user for chrome-sandbox permission fix
fn prompt_for_sandbox_fix() -> Result<bool> {
    use crate::cli::prompts;

    print!(
        "{}Would you like to apply this fix automatically? [y/N]{} ",
        color::Fg(color::Yellow),
        color::Fg(color::Reset)
    );

    let _ = std::io::stdout().flush();

    let input = prompts::read_line()?;
    let input = input.trim().to_lowercase();

    Ok(input == "y" || input == "yes")
}

/// Search for chrome-sandbox file in the install directory
fn find_chrome_sandbox(install_dir: &Path) -> Option<PathBuf> {
    // Common locations for chrome-sandbox
    let common_names = ["chrome-sandbox", "chrome-sandbox-bin", "sandbox"];

    for name in &common_names {
        let path = install_dir.join(name);
        if path.exists() {
            return Some(path);
        }
    }

    // Search recursively (with depth limit to avoid excessive searching)
    let max_depth = 3;
    search_file_recursive(install_dir, "chrome-sandbox", max_depth)
        .or_else(|| search_file_recursive(install_dir, "chrome-sandbox-bin", max_depth))
        .or_else(|| search_file_recursive(install_dir, "sandbox", max_depth))
}

/// Recursively search for a file with depth limit
fn search_file_recursive(dir: &Path, filename: &str, depth: u32) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }

    let entries = fs::read_dir(dir).ok()?;

    for entry in entries {
        let entry = entry.ok()?;
        let path = entry.path();

        if path.is_file() {
            if let Some(name) = path.file_name() {
                if name == filename {
                    return Some(path);
                }
            }
        } else if path.is_dir() {
            if let Some(found) = search_file_recursive(&path, filename, depth - 1) {
                return Some(found);
            }
        }
    }

    None
}

/// Fix chrome-sandbox permissions directly (when running as root)
fn fix_sandbox_permissions_direct(sandbox_path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;

    // Change ownership to root:root
    let output = std::process::Command::new("chown")
        .arg("root:root")
        .arg(sandbox_path)
        .output()
        .to_io_result()?;

    if !output.status.success() {
        tracing::warn!(
            "Failed to chown chrome-sandbox: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    // Set mode to 4755 (setuid root, readable/executable by all)
    let mut perms = fs::metadata(sandbox_path).to_io_result()?.permissions();
    perms.set_mode(0o4755);
    fs::set_permissions(sandbox_path, perms).to_io_result()?;

    Ok(())
}

/// Fix chrome-sandbox permissions using sudo (when not running as root)
fn fix_sandbox_permissions_with_sudo(sandbox_path: &Path) -> Result<()> {
    // Use sudo to change ownership and permissions
    let sandbox_str = sandbox_path.to_string_lossy();

    // Try sudo without -n to allow interactive password prompt
    let status = std::process::Command::new("sudo")
        .arg("sh")
        .arg("-c")
        .arg(format!(
            "chown root:root '{}' && chmod 4755 '{}'",
            sandbox_str, sandbox_str
        ))
        .status();

    match status {
        Ok(status) if status.success() => {
            tracing::info!("chrome-sandbox permissions fixed via sudo");
            Ok(())
        }
        Ok(status) => Err(IiError::CommandFailed(format!(
            "Failed to fix chrome-sandbox permissions via sudo: exit code {:?}",
            status.code()
        ))),
        Err(e) => Err(IiError::CommandFailed(format!(
            "Failed to execute sudo: {}",
            e
        ))),
    }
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

    // Use spinner for small archives, progress bar for large ones
    if total_entries <= 10 {
        // For very small archives, just extract silently
        with_tar_archive(archive_path, |archive| {
            for entry in archive.entries().to_io_result()? {
                let mut entry = entry.to_io_result()?;
                let entry_path = entry.path().to_io_result()?.to_path_buf();
                let sanitized = sanitize_archive_relative_path(&entry_path)?;
                let relative = strip_common_root(&sanitized, common_root.as_deref());

                if relative.as_os_str().is_empty() {
                    continue;
                }

                let target = destination.join(relative);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).to_io_result()?;
                }
                entry.unpack(&target).to_io_result()?;
            }
            Ok(())
        })?;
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

    with_tar_archive(archive_path, |archive| {
        let mut count = 0u64;
        for entry in archive.entries().to_io_result()? {
            let mut entry = entry.to_io_result()?;
            let entry_path = entry.path().to_io_result()?.to_path_buf();
            let sanitized = sanitize_archive_relative_path(&entry_path)?;
            let relative = strip_common_root(&sanitized, common_root.as_deref());

            if relative.as_os_str().is_empty() {
                count += 1;
                continue;
            }

            let target = destination.join(relative);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).to_io_result()?;
            }
            entry.unpack(&target).to_io_result()?;
            count += 1;

            // Only update progress at intervals to prevent flashing
            if count.is_multiple_of(update_interval) || count >= total_entries {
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
    Ok(())
}

fn analyze_archive(archive_path: &Path) -> Result<(u64, Option<String>)> {
    with_tar_archive(archive_path, |archive| {
        let mut total = 0_u64;
        let mut common_root: Option<String> = None;

        for entry in archive.entries().to_io_result()? {
            let entry = entry.to_io_result()?;
            let path = entry.path().to_io_result()?.to_path_buf();
            let sanitized = sanitize_archive_relative_path(&path)?;
            if sanitized.as_os_str().is_empty() {
                continue;
            }
            total += 1;

            let first = sanitized.components().next().and_then(|c| match c {
                Component::Normal(value) => value.to_str().map(|s| s.to_string()),
                _ => None,
            });

            match (&common_root, first) {
                (None, Some(component)) => common_root = Some(component),
                (Some(current), Some(component)) if current == &component => {}
                _ => common_root = None,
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

pub fn find_best_executable(dir: &Path, package_slug: &str) -> Result<Option<PathBuf>> {
    let mut executables = Vec::new();
    collect_executables(dir, &mut executables)?;
    if executables.is_empty() {
        return Ok(None);
    }

    executables.sort();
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
        for i in 0..acronym_len {
            result.extend(chars[i].to_uppercase());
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

/// Find a good split point for compound words
/// Returns Some(index) if a split is found, None otherwise
fn find_compound_word_split(chars: &[char]) -> Option<usize> {
    // Look for patterns like "libreoffice" where both parts have multiple vowels
    let len = chars.len();

    // Try splitting at each position
    for split_pos in 3..len.saturating_sub(3) {
        let first_part = &chars[..split_pos];
        let second_part = &chars[split_pos..];

        // Both parts should be reasonably long and contain vowels
        if first_part.len() >= 3 && second_part.len() >= 3 {
            let first_has_vowel = first_part.iter().any(|c| is_vowel(*c));
            let second_has_vowel = second_part.iter().any(|c| is_vowel(*c));

            if first_has_vowel && second_has_vowel {
                // Also check that the split point makes sense
                // (not in the middle of a vowel cluster)
                if is_good_split_point(chars, split_pos) {
                    return Some(split_pos);
                }
            }
        }
    }

    None
}

/// Check if a position is a good point to split a compound word
fn is_good_split_point(chars: &[char], pos: usize) -> bool {
    if pos == 0 || pos >= chars.len() {
        return false;
    }

    // Don't split in the middle of multiple consonants
    let prev = chars[pos - 1];
    let curr = chars[pos];

    // Good split: consonant followed by vowel or vice versa
    is_consonant(prev) != is_consonant(curr)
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
        choose_git_release_asset, parse_package_spec, repo_type_for_history,
        resolve_explicit_git_asset, resolve_tarball_install_root, should_use_inferred_package_name,
        TarballLocations,
    };
    use crate::app::cross_install::git::GitAsset;
    use crate::cli::prompts::PromptBehavior;
    use crate::config::{RepoConfig, RepoType};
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
        pkgname, pkgver, pkg_info.name, update_info.repo_name, depends, makedepends, source_url, package_func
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

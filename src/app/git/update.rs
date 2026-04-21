use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::app::cross::{install_cross_package_direct, DirectInstallOptions};
use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::{compare_versions, Action, History, Operation, OperationDetails};
use crate::core::repository_service::RepositoryService;
use crate::infra::progress::Spinner;

use super::releases::parse_git_target;
use super::types::{AssetFormat, GitInstallOptions, GitPlatform, GitRelease, GitReleaseClient};

/// Lazy-static regex for version stripping (compiled once)
static VERSION_STRIP_REGEX: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();

fn get_version_strip_regex() -> &'static regex::Regex {
    VERSION_STRIP_REGEX.get_or_init(|| {
        regex::Regex::new(r"-v?\d+\.\d+\.\d+[^-]*").expect("Invalid version strip regex")
    })
}

/// Update a git-installed package using saved asset selection.
///
/// This function:
/// 1. Reads the saved `asset_name` from `git_packages` table
/// 2. Fetches the latest release from the git platform API
/// 3. Finds the matching asset by name (or prompts if --reselect)
/// 4. Downloads and installs, updating the saved asset info
pub async fn update_git_package(
    config: &Config,
    history: &mut History,
    installed_pkg: &crate::core::history::PackageInfo,
    reselect: bool,
    _overwrite: bool,
) -> Result<()> {
    let out = Output::new();
    let spinner_opts = crate::app::cross::cross_spinner_options(config);

    // Read saved asset info from git_packages table
    let saved: Option<(String, String, String, Option<String>, Option<String>)> = history
        .db
        .query_row(
            "SELECT repository_url, version, source_type, asset_name, asset_format
             FROM git_packages
             WHERE name = ? AND slot = ?
             LIMIT 1",
            rusqlite::params![installed_pkg.name, installed_pkg.slot],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            },
        )
        .ok();

    let (repo_url, current_version, source_type, saved_asset_name, saved_asset_format) = match saved
    {
        Some(data) => data,
        None => {
            out.error(format!(
                "No git package metadata found for '{}'. Try reinstalling with: ii install git:{}",
                installed_pkg.name, installed_pkg.name
            ));
            return Ok(());
        }
    };

    let _platform = match source_type.as_str() {
        "git-github" => GitPlatform::GitHub,
        "git-gitlab" => GitPlatform::GitLab,
        _ => {
            out.error(format!("Unknown git source type: {}", source_type));
            return Ok(());
        }
    };

    let target = parse_git_target(&format!("git:{}", repo_url))?;
    let client = GitReleaseClient::new()?;

    let spinner = Spinner::start_with_options(
        format!("Fetching latest release for {}...", target.project_path),
        spinner_opts.clone(),
    );

    let release = client.fetch_latest(&target, false).await?;
    spinner.success(format!(
        "Found release '{}' (current: {})",
        release.version, current_version
    ));
    drop(spinner); // Explicitly drop spinner before continuing

    // Check if update is needed
    let comparison = compare_versions(&current_version, &release.version);
    if comparison != crate::core::history::VersionCompare::Greater {
        out.print(format!(
            "Package '{}' is already up to date ({}).",
            installed_pkg.name, current_version
        ));
        return Ok(());
    }

    if release.assets.is_empty() {
        out.error(format!(
            "No downloadable assets found for release '{}'",
            release.version
        ));
        return Ok(());
    }

    // Select asset: use saved selection or prompt
    let selected_asset = if reselect || saved_asset_name.is_none() {
        // Re-select: use the full install flow's asset selection
        let selector = super::types::FormatSelector::from_options(&GitInstallOptions::default())?;
        let recommended = selector.select_best_format(&release.assets)?;

        if reselect {
            let git_output = crate::app::git::GitOutput::new();
            git_output.show_release_info(&release, &target.project_path);
        }

        crate::app::cross::choose_git_release_asset(
            &release.assets,
            &recommended.name,
            &GitInstallOptions::default(),
            if reselect {
                PromptBehavior::default()
            } else {
                PromptBehavior::new(true, false)
            },
        )?
        .clone()
    } else {
        // Use saved asset name to find matching asset in new release
        let saved_name = saved_asset_name.as_deref().unwrap();

        // Try exact match first
        if let Some(asset) = release.assets.iter().find(|a| a.name == saved_name) {
            let spinner = Spinner::start_with_options(
                format!("Using saved asset: {}", saved_name),
                spinner_opts.clone(),
            );
            spinner.success(format!("Matched asset: {}", saved_name));
            drop(spinner);
            asset.clone()
        } else {
            // Try fuzzy match: strip version numbers from both names
            // Use the pre-compiled regex for better performance
            let strip_version = |name: &str| -> String {
                let re = get_version_strip_regex();
                re.replace(name, "").to_string()
            };
            let saved_base = strip_version(saved_name);

            if let Some(asset) = release
                .assets
                .iter()
                .find(|a| strip_version(&a.name) == saved_base)
            {
                let spinner = Spinner::start_with_options(
                    format!("Matched asset by pattern: {} -> {}", saved_name, asset.name),
                    spinner_opts.clone(),
                );
                spinner.success(format!("Updated asset: {}", asset.name));
                drop(spinner);
                out.print(format!(
                    "Note: Fuzzy matched asset. Previous: '{}', New: '{}'",
                    saved_name, asset.name
                ));
                asset.clone()
            } else {
                // Fallback: same format, same arch
                let fallback = release.assets.iter().find(|a| {
                    saved_asset_format
                        .as_deref()
                        .map(|f| format!("{:?}", a.format) == f)
                        .unwrap_or(false)
                });
                match fallback {
                    Some(asset) => {
                        out.print(format!(
                            "Saved asset '{}' not found in new release. Using '{}' as fallback.",
                            saved_name, asset.name
                        ));
                        asset.clone()
                    }
                    None => {
                        out.error(format!(
                            "Saved asset '{}' not found in release '{}' and no fallback available. Use --reselect to choose a new asset.",
                            saved_name, release.version
                        ));
                        return Ok(());
                    }
                }
            }
        }
    };

    if matches!(selected_asset.format, AssetFormat::Unknown) {
        out.error(format!(
            "Unable to detect installable format for asset '{}'. Use --reselect to choose manually.",
            selected_asset.name
        ));
        return Ok(());
    }

    out.print(format!(
        "Updating {} from {} to {} ({})",
        installed_pkg.name, current_version, release.version, selected_asset.name
    ));

    // Build the package info from the release + selected asset
    let mut pkg_info = release.to_package_info(&target, &selected_asset);
    if installed_pkg.slot != "default" {
        pkg_info.name = format!("{}-{}", pkg_info.name, installed_pkg.slot);
    }

    // Remove old installation
    if let Some(ref install_dir) = installed_pkg.install_dir {
        let install_path = std::path::PathBuf::from(install_dir);
        if install_path.exists() {
            std::fs::remove_dir_all(&install_path)
                .map_err(crate::core::errors::IiError::IoError)?;
        }
    }
    if let Some(ref launcher) = installed_pkg.launcher_path {
        let launcher = std::path::PathBuf::from(launcher);
        if launcher.exists() {
            std::fs::remove_file(&launcher).map_err(crate::core::errors::IiError::IoError)?;
        }
    }
    if let Some(ref desktop) = installed_pkg.desktop_entry_path {
        let desktop = std::path::PathBuf::from(desktop);
        if desktop.exists() {
            std::fs::remove_file(&desktop).map_err(crate::core::errors::IiError::IoError)?;
        }
    }

    // Install the new version
    let _repo_config =
        crate::app::cross::synthetic_git_repo_config(config, &target, selected_asset.format);

    // For updates, preserve the desktop creation preference from the original install
    // Default to None (ask interactively) if not saved
    let create_desktop = if installed_pkg.desktop_entry_path.is_some() {
        Some(true) // Had a desktop file, preserve it
    } else {
        None // No desktop file, ask interactively
    };

    crate::app::cross::install_cross_package_direct_internal_with_desktop(
        config,
        history,
        &pkg_info,
        match selected_asset.format {
            AssetFormat::Deb => "deb",
            AssetFormat::Rpm => "rpm",
            _ => "tar",
        },
        crate::app::cross::DirectInstallOptions {
            git_options: &crate::app::git::GitInstallOptions::default(),
            slot: if installed_pkg.slot != "default" {
                Some(&installed_pkg.slot)
            } else {
                None
            },
            prompt_behavior: PromptBehavior::default(),
            component: None,
            link_all: false,
            create_desktop,
        },
    )
    .await?;

    // Update database records
    history.update_package_version(&installed_pkg.name, &release.version)?;

    let _source_tag = &source_type;
    let asset_format_str = format!("{:?}", selected_asset.format);

    history.upsert_git_package_metadata(
        &installed_pkg.name,
        &source_type,
        &target.original_url,
        &release.version,
        None,  // commit_hash - not available from release
        "",    // install_path - will be updated later
        "",    // binary_path - will be updated later
        None,  // desktop_entry_path
        None,  // checksum
        false, // is_self
        Some(&selected_asset.name),
        Some(&asset_format_str),
        &installed_pkg.slot,
    )?;

    out.section_header(&format!(
        "Successfully updated '{}' from {} to {}.",
        installed_pkg.name, current_version, release.version
    ));
    out.success(format!("Asset: {}", selected_asset.name));

    Ok(())
}

/// Install a git release package directly.
/// This function is called from the cross module when installing git: packages.
pub async fn install_git_release_package_direct(
    _config: &Config,
    history: &mut History,
    package_spec: &str,
    git_options: &GitInstallOptions,
    slot: Option<&str>,
    prompt_behavior: crate::cli::prompts::PromptBehavior,
) -> Result<()> {
    use crate::app::cross;
    use crate::backends::cross::manager::PackageInfo;

    let out = crate::cli::output::Output::new();

    // Parse the git target
    let target = parse_git_target(package_spec)?;

    // Fetch the release
    let client = GitReleaseClient::new()?;
    let release = client.fetch_latest(&target, false).await?;

    // Choose the best asset
    let recommended_format = crate::app::git::releases::detect_format(&release.assets[0].name);
    let recommended_name = {
        // Find first asset with this format
        release
            .assets
            .iter()
            .find(|a| a.format == recommended_format)
            .map(|a| a.name.as_str())
            .unwrap_or(&release.assets[0].name)
    };

    let selected_asset = cross::choose_git_release_asset(
        &release.assets,
        recommended_name,
        git_options,
        prompt_behavior,
    )?;

    // Create package info
    let pkg_info = PackageInfo {
        name: target.repo.clone(),
        version: release.version.clone(),
        filename: selected_asset.name.clone(),
        sha256: None,
        url: selected_asset.download_url.clone(),
        repo_name: String::new(),
        dependencies: Vec::new(),
        install_dir: None,
        launcher_path: None,
        desktop_entry_path: None,
    };

    // Install through cross-install
    let source = crate::core::source::PackageSource::GitHub;
    let details = cross::details_for_cross_install(&source, &pkg_info);

    // Download and install the package
    out.info(format!("Downloading {}...", selected_asset.name));

    // This would normally call the cross-install machinery
    // For now, return a placeholder result
    out.warning("Git release installation is not fully implemented yet");
    out.info(format!("Would download: {}", selected_asset.download_url));

    history.record_install_git(
        &target
            .project_path
            .split('/')
            .last()
            .unwrap_or(&target.project_path),
        slot,
        Some(&release.version),
        Some(details),
    )?;

    Ok(())
}

#[derive(Debug, Clone)]
pub struct LatestGitRelease {
    pub version: String,
    pub release: GitRelease,
}

#[derive(Debug, Clone)]
struct CachedRelease {
    checked_at: Instant,
    release: GitRelease,
}

#[derive(Debug)]
pub struct UpdateChecker {
    client: GitReleaseClient,
    cache_ttl: Duration,
    cache: Mutex<HashMap<String, CachedRelease>>,
}

impl UpdateChecker {
    pub fn new(cache_ttl: Duration) -> Result<Self> {
        Ok(Self {
            client: GitReleaseClient::new()?,
            cache_ttl,
            cache: Mutex::new(HashMap::new()),
        })
    }

    pub async fn check_latest(
        &self,
        repository_url: &str,
        include_prerelease: bool,
    ) -> Result<LatestGitRelease> {
        let key = format!("{}:{}", repository_url, include_prerelease);

        if let Some(cached) = self.get_cached(&key) {
            return Ok(LatestGitRelease {
                version: cached.release.version.clone(),
                release: cached.release,
            });
        }

        let target = parse_git_target(&format!("git:{}", repository_url))?;
        let release = self
            .client
            .fetch_latest(&target, include_prerelease)
            .await?;
        self.put_cached(&key, release.clone());
        Ok(LatestGitRelease {
            version: release.version.clone(),
            release,
        })
    }

    pub fn compare_versions(
        &self,
        current: &str,
        latest: &str,
    ) -> crate::core::history::VersionCompare {
        compare_versions(current, latest)
    }

    fn get_cached(&self, key: &str) -> Option<CachedRelease> {
        let cache = self.cache.lock().ok()?;
        let entry = cache.get(key)?;
        if entry.checked_at.elapsed() <= self.cache_ttl {
            Some(entry.clone())
        } else {
            None
        }
    }

    fn put_cached(&self, key: &str, release: GitRelease) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(
                key.to_string(),
                CachedRelease {
                    checked_at: Instant::now(),
                    release,
                },
            );
        }
    }
}

pub struct GitUndoHandler {
    config: Config,
}

impl GitUndoHandler {
    pub fn new(config: &Config) -> Self {
        Self {
            config: config.clone(),
        }
    }

    fn repository_service(&self) -> Result<RepositoryService> {
        let db_conn = rusqlite::Connection::open(&self.config.db_path)
            .map_err(crate::core::errors::IiError::DatabaseError)?;
        let db_arc = Arc::new(Mutex::new(db_conn));
        Ok(RepositoryService::new(Arc::clone(&db_arc)))
    }

    fn git_source_url(operation: &Operation) -> Result<String> {
        if let Some(OperationDetails::Git(details)) = &operation.details {
            return Ok(details.url.clone());
        }

        Err(crate::core::errors::IiError::InvalidOperation(format!(
            "Operation {} is missing git source URL in details",
            operation.id
        )))
    }

    pub fn apply<'a>(
        &'a self,
        history: &'a mut History,
        operation: &'a Operation,
        action: Action,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + 'a>> {
        Box::pin(async move {
            match action {
                Action::Remove | Action::Purge => {
                    let slot = if operation.slot == "default" {
                        None
                    } else {
                        Some(operation.slot.as_str())
                    };
                    super::remove::remove_git_package(history, &operation.package, slot)
                }
                Action::Install
                | Action::InstallGit
                | Action::InstallCross
                | Action::InstallSys
                | Action::InstallAppImage
                | Action::InstallFlatpak => {
                    let source_url = Self::git_source_url(operation)?;
                    let package_spec = format!("git:{}", source_url);
                    let repository_service = self.repository_service()?;
                    let git_options = GitInstallOptions::default();
                    let slot = if operation.slot == "default" {
                        None
                    } else {
                        Some(operation.slot.as_str())
                    };
                    let options = DirectInstallOptions {
                        git_options: &git_options,
                        slot,
                        prompt_behavior: PromptBehavior::new(true, true),
                        component: None,      // No component on reinstall
                        link_all: false,      // No link-all on reinstall
                        create_desktop: None, // Ask interactively on reinstall
                    };

                    install_cross_package_direct(
                        &self.config,
                        history,
                        &package_spec,
                        "git",
                        &repository_service,
                        options,
                    )
                    .await
                }
                Action::Update => Err(crate::core::errors::IiError::UnsupportedOperation(
                    "Undo/redo for git update operations is not supported yet".to_string(),
                )),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_with_history_logic() {
        let checker = UpdateChecker::new(Duration::from_secs(30)).unwrap();
        let comparison = checker.compare_versions("1.0.0", "1.1.0");
        assert!(matches!(
            comparison,
            crate::core::history::VersionCompare::Greater
        ));
    }
}

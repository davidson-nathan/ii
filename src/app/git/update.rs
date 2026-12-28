use std::collections::HashMap;
use std::future::Future;
use std::os::unix::fs::PermissionsExt;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::app::cross::{install_cross_package_direct, DirectInstallOptions};
use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::{compare_versions, Action, History, Operation, OperationDetails};
use crate::core::repository_service::RepositoryService;
use crate::infra::progress::Spinner;

use super::releases::parse_git_target;
use super::types::{
    AssetFormat, GitAsset, GitInstallOptions, GitPlatform, GitRelease, GitReleaseClient,
};

/// Type alias for git package metadata from database
type GitPackageMetadata = (String, String, String, Option<String>, Option<String>);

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
    prompt_behavior: crate::cli::prompts::PromptBehavior,
) -> Result<()> {
    let out = Output::new();
    let spinner_opts = crate::app::cross::cross_spinner_options(config);

    // Read saved asset info from git_packages table
    let saved: Option<GitPackageMetadata> = history
        .db
        .query_row(
            "SELECT gpd.repository_url, p.version, p.source_type, gpd.asset_name, gpd.asset_format
             FROM git_package_details gpd
             JOIN packages p ON gpd.package_id = p.id
             WHERE p.name = ? AND p.slot = ? AND p.status = 'installed'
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
                "No git package metadata found for '{}'. Try reinstalling with: ii git:{}",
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
        spinner_opts,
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
                spinner_opts,
            );
            spinner.success(format!("Matched asset: {}", saved_name));
            drop(spinner);
            asset.clone()
        } else {
            // Try fuzzy match: strip version numbers from both names
            let strip_version = crate::infra::version_text::strip_version;
            let saved_base = strip_version(saved_name);

            if let Some(asset) = release
                .assets
                .iter()
                .find(|a| strip_version(&a.name) == saved_base)
            {
                let spinner = Spinner::start_with_options(
                    format!("Matched asset by pattern: {} -> {}", saved_name, asset.name),
                    spinner_opts,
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

    if !selected_asset.format.is_supported_install_format() {
        out.error(format!(
            "Unsupported format for asset '{}'. Supported formats: {}",
            selected_asset.name,
            AssetFormat::supported_install_formats_display()
        ));
        return Ok(());
    }

    out.print(format!(
        "Updating {} from {} to {} ({})",
        installed_pkg.name, current_version, release.version, selected_asset.name
    ));

    // ============================================================
    // STEP 1: Download the asset to cache
    // ============================================================
    out.info(format!("Downloading {}...", selected_asset.name));

    let downloads_dir = config.cache_dir.join("downloads");
    std::fs::create_dir_all(&downloads_dir)?;

    crate::infra::verification::validate_asset_name(&selected_asset.name)?;
    let download_path = downloads_dir.join(&selected_asset.name);
    let mut downloader =
        crate::infra::download::Downloader::new().with_rate_limiter(config.rate_limiter.clone());

    let repo = format!("https://{}/{}/", target.host, target.project_path);
    let provenance = crate::infra::verification::git_download(
        config,
        &release,
        &selected_asset,
        &repo,
        &download_path,
        &mut downloader,
    )
    .await?;

    // DEB/RPM updates use direct extraction (same as install, preserves slots).
    if matches!(selected_asset.format, AssetFormat::Deb | AssetFormat::Rpm) {
        out.info("Extracting update...");

        use crate::security::Security;
        let is_root = Security::is_root();

        let install_root = if is_root {
            std::path::PathBuf::from("/opt/ii/apps")
        } else {
            dirs::data_local_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
                .join("ii/apps")
        };

        let install_dir = if installed_pkg.slot == "default" {
            install_root.join(&installed_pkg.name)
        } else {
            install_root.join(format!("{}-{}", installed_pkg.name, installed_pkg.slot))
        };

        // Backup existing installation in a journaled, temp backup path.
        // The transaction is committed after history is recorded, which
        // deletes the backup; in-flight crash safety comes from the journal.
        let id = crate::infra::random::random_uuid_v4()?;
        let transaction_id = format!("update-git-{id}");
        let backup_dir = install_dir.with_extension(format!("ii-prev-{id}"));
        let mut transaction =
            crate::core::transaction::Transaction::new(&transaction_id, &config.journal_dir)?;
        if install_dir.exists() {
            transaction.backup_existing(&install_dir, &backup_dir)?;
        }

        std::fs::create_dir_all(&install_dir)?;

        let extract_result = match selected_asset.format {
            AssetFormat::Deb => {
                crate::app::git::install::extract_deb_to_dir(&download_path, &install_dir)
            }
            AssetFormat::Rpm => {
                crate::app::git::install::extract_rpm_to_dir(&download_path, &install_dir)
            }
            _ => unreachable!(),
        };

        if let Err(e) = extract_result {
            transaction.rollback()?;
            return Err(e);
        }

        // Find the best executable
        let Some(executable) =
            crate::app::git::install::find_executable(&install_dir, &installed_pkg.name, None)
        else {
            transaction.rollback()?;
            return Err(IiError::PackageOperationFailed(
                "No executable found in package".to_string(),
            ));
        };

        // Create/update symlink in bin dir
        let bin_dir = if is_root {
            std::path::PathBuf::from("/usr/local/bin")
        } else {
            dirs::executable_dir().ok_or_else(|| {
                IiError::IoError(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "Cannot determine executable directory",
                ))
            })?
        };
        std::fs::create_dir_all(&bin_dir)?;
        let launcher_path = if installed_pkg.slot == "default" {
            bin_dir.join(&installed_pkg.name)
        } else {
            bin_dir.join(format!("{}-{}", installed_pkg.name, installed_pkg.slot))
        };
        if let Err(error) = crate::app::git::install::create_symlink(&executable, &launcher_path) {
            transaction.rollback()?;
            return Err(error);
        }

        if let Err(error) = history.update_package_version(
            &installed_pkg.name,
            &installed_pkg.slot,
            &release.version,
        ) {
            transaction.rollback()?;
            return Err(error);
        }

        let source_tag = match target.platform {
            crate::app::git::types::GitPlatform::GitHub => "git-github",
            crate::app::git::types::GitPlatform::GitLab => "git-gitlab",
        };

        let asset_format_str = format!("{:?}", selected_asset.format);

        if let Err(error) = history.upsert_git_package_metadata(
            &installed_pkg.name,
            source_tag,
            &target.original_url,
            &release.version,
            None,
            &install_dir.to_string_lossy(),
            &executable.to_string_lossy(),
            &launcher_path.to_string_lossy(),
            None,
            None,
            false,
            Some(&selected_asset.name),
            Some(&asset_format_str),
            &installed_pkg.slot,
        ) {
            let _ = history.update_package_version(
                &installed_pkg.name,
                &installed_pkg.slot,
                &current_version,
            );
            transaction.rollback()?;
            return Err(error);
        }
        let source = match target.platform {
            crate::app::git::types::GitPlatform::GitHub => {
                crate::core::source::PackageSource::GitHub
            }
            crate::app::git::types::GitPlatform::GitLab => {
                crate::core::source::PackageSource::GitLab
            }
        };
        let record_result = history
            .record_update_with_context(
                &installed_pkg.name,
                source,
                &installed_pkg.slot,
                &current_version,
                &release.version,
                None,
                None,
                None,
                None,
            )
            .and_then(|id| history.record_verification(id, &provenance));
        if let Err(error) = record_result {
            let _ = history.update_package_version(
                &installed_pkg.name,
                &installed_pkg.slot,
                &current_version,
            );
            transaction.rollback()?;
            return Err(error);
        }
        transaction.commit()?;

        out.section_header(&format!(
            "Successfully updated '{}' from {} to {}.",
            installed_pkg.name, current_version, release.version
        ));
        out.success(format!("Asset: {}", selected_asset.name));

        return Ok(());
    }

    // ============================================================
    // STEP 2: Extract to TEMPORARY location
    // DON'T touch existing files yet!
    // ============================================================
    out.info("Extracting package...");

    use crate::security::Security;
    let is_root = Security::is_root();

    let install_root = if is_root {
        std::path::PathBuf::from("/opt/ii/apps")
    } else {
        dirs::data_local_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("~/.local/share"))
            .join("ii/apps")
    };

    let install_dir = if installed_pkg.slot == "default" {
        install_root.join(&installed_pkg.name)
    } else {
        install_root.join(format!("{}-{}", installed_pkg.name, installed_pkg.slot))
    };

    // Create a temp directory for extraction
    let temp_extract_dir = install_root.with_extension("tmp");
    if temp_extract_dir.exists() {
        std::fs::remove_dir_all(&temp_extract_dir)?;
    }
    std::fs::create_dir_all(&temp_extract_dir)?;

    // Extract to temp directory
    let extract_result = match selected_asset.format {
        AssetFormat::TarGz
        | AssetFormat::TarXz
        | AssetFormat::TarBz2
        | AssetFormat::TarZst
        | AssetFormat::Zip => crate::infra::safe_extract::extract_verified(
            &download_path,
            &temp_extract_dir,
            &crate::infra::safe_extract::ExtractPolicy::default(),
            provenance.expected_checksum.as_deref(),
            |_| {},
        ),
        AssetFormat::AppImage => {
            // For AppImage, just copy to temp
            let temp_appimage = temp_extract_dir.join(&selected_asset.name);
            std::fs::copy(&download_path, &temp_appimage)?;
            Ok(())
        }
        _ => Err(crate::core::errors::IiError::UnsupportedOperation(format!(
            "Unsupported format for update: {:?}",
            selected_asset.format
        ))),
    };

    // If extraction failed, clean up temp and return error
    if let Err(ref extract_err) = extract_result {
        out.error(format!("Extraction failed: {}", extract_err));
        let _ = std::fs::remove_dir_all(&temp_extract_dir);
        return extract_result;
    }

    // ============================================================
    // STEP 3: Extraction succeeded! Now rename old version to backup
    // This is our backup - use mv (fast!). The backup is a temp sibling
    // directory that the transaction commit removes after history is recorded.
    // ============================================================
    out.info("Backing up current version...");

    let id = crate::infra::random::random_uuid_v4()?;
    let transaction_id = format!("update-git-{id}");
    let mut transaction =
        crate::core::transaction::Transaction::new(&transaction_id, &config.journal_dir)?;
    let backup_dir = install_dir.with_extension(format!("ii-prev-{id}"));
    if install_dir.exists() {
        transaction.backup_existing(&install_dir, &backup_dir)?;
    }

    // ============================================================
    // STEP 4: Move extracted files to final location (atomic)
    // ============================================================
    out.info("Installing new version...");

    let mut updated_paths = None;
    let install_result = (|| -> Result<()> {
        match selected_asset.format {
            AssetFormat::TarGz
            | AssetFormat::TarXz
            | AssetFormat::TarBz2
            | AssetFormat::TarZst
            | AssetFormat::Zip => {
                // Move temp extract to final location
                if let Err(e) = transaction.move_path(&temp_extract_dir, &install_dir) {
                    Err(e)
                } else {
                    // Success - find executable and create symlink
                    let executable = crate::app::git::install::find_executable(
                        &install_dir,
                        &installed_pkg.name,
                        None,
                    )
                    .ok_or_else(|| {
                        crate::core::errors::IiError::PackageOperationFailed(
                            "No executable found".to_string(),
                        )
                    })?;

                    let bin_dir = if is_root {
                        std::path::PathBuf::from("/usr/local/bin")
                    } else {
                        dirs::executable_dir()
                            .unwrap_or_else(|| std::path::PathBuf::from("~/.local/bin"))
                    };
                    std::fs::create_dir_all(&bin_dir)?;

                    let launcher_path = if installed_pkg.slot == "default" {
                        bin_dir.join(&installed_pkg.name)
                    } else {
                        bin_dir.join(format!("{}-{}", installed_pkg.name, installed_pkg.slot))
                    };

                    crate::app::git::install::create_symlink(&executable, &launcher_path)?;
                    updated_paths = Some((executable.clone(), launcher_path));

                    // Detect and prompt to fix chrome-sandbox permissions
                    use crate::app::common::sandbox_fix;
                    let _ =
                        sandbox_fix::detect_and_prompt_sandbox_fix(&install_dir, prompt_behavior);

                    // Scan extract tree for shipped systemd units
                    let out = crate::cli::output::Output::new();
                    crate::app::common::service_detect::notify_if_service_required_from_tree(
                        &installed_pkg.name,
                        &install_dir,
                        prompt_behavior,
                        &out,
                    );

                    Ok(())
                }
            }
            AssetFormat::AppImage => {
                // For AppImage, the temp dir contains the appimage file
                let temp_appimage = temp_extract_dir.join(&selected_asset.name);
                if !temp_appimage.exists() {
                    return Err(crate::core::errors::IiError::PackageOperationFailed(
                        "AppImage not found in temp".to_string(),
                    ));
                }

                // Create install dir
                std::fs::create_dir_all(&install_dir)?;

                // Move AppImage to install dir
                let dest_appimage = install_dir.join(&selected_asset.name);
                if let Err(e) = std::fs::rename(&temp_appimage, &dest_appimage) {
                    return Err(crate::core::errors::IiError::IoError(e));
                }

                // Make executable
                let mut perms = std::fs::metadata(&dest_appimage)?.permissions();
                perms.set_mode(perms.mode() | 0o755);
                std::fs::set_permissions(&dest_appimage, perms)?;

                // Create symlink
                let bin_dir = if is_root {
                    std::path::PathBuf::from("/usr/local/bin")
                } else {
                    dirs::executable_dir()
                        .unwrap_or_else(|| std::path::PathBuf::from("~/.local/bin"))
                };
                std::fs::create_dir_all(&bin_dir)?;

                let launcher_path = if installed_pkg.slot == "default" {
                    bin_dir.join(&installed_pkg.name)
                } else {
                    bin_dir.join(format!("{}-{}", installed_pkg.name, installed_pkg.slot))
                };

                crate::app::git::install::create_symlink(&dest_appimage, &launcher_path)?;
                updated_paths = Some((dest_appimage, launcher_path));

                Ok(())
            }
            _ => Ok(()),
        }
    })();

    // ============================================================
    // STEP 5: Handle result
    // ============================================================
    match install_result {
        Ok(_) => {
            // Clean up temp dir if it still exists
            if temp_extract_dir.exists() {
                let _ = std::fs::remove_dir_all(&temp_extract_dir);
            }

            // Record history before committing the file swap so a database
            // failure rolls the transaction back instead of leaving the new
            // version installed without a matching history entry.
            let record_result = (|| -> Result<()> {
                history.update_package_version(
                    &installed_pkg.name,
                    &installed_pkg.slot,
                    &release.version,
                )?;

                let source_tag = match target.platform {
                    crate::app::git::types::GitPlatform::GitHub => "git-github",
                    crate::app::git::types::GitPlatform::GitLab => "git-gitlab",
                };

                let asset_format_str = format!("{:?}", selected_asset.format);
                let (binary_path, launcher_path) = updated_paths.as_ref().ok_or_else(|| {
                    IiError::PackageOperationFailed("Missing updated launcher paths".to_string())
                })?;

                history.upsert_git_package_metadata(
                    &installed_pkg.name,
                    source_tag,
                    &target.original_url,
                    &release.version,
                    None, // commit_hash
                    &install_dir.to_string_lossy(),
                    &binary_path.to_string_lossy(),
                    &launcher_path.to_string_lossy(),
                    None,  // desktop_entry_path
                    None,  // checksum
                    false, // is_self
                    Some(&selected_asset.name),
                    Some(&asset_format_str),
                    &installed_pkg.slot,
                )?;
                let source = match target.platform {
                    crate::app::git::types::GitPlatform::GitHub => {
                        crate::core::source::PackageSource::GitHub
                    }
                    crate::app::git::types::GitPlatform::GitLab => {
                        crate::core::source::PackageSource::GitLab
                    }
                };
                let operation = history.record_update_with_context(
                    &installed_pkg.name,
                    source,
                    &installed_pkg.slot,
                    &current_version,
                    &release.version,
                    None,
                    None,
                    None,
                    None,
                )?;
                history.record_verification(operation, &provenance)?;
                Ok(())
            })();
            if let Err(error) = record_result {
                transaction.rollback()?;
                return Err(error);
            }
            transaction.commit()?;

            out.section_header(&format!(
                "Successfully updated '{}' from {} to {}.",
                installed_pkg.name, current_version, release.version
            ));
            out.success(format!("Asset: {}", selected_asset.name));

            Ok(())
        }
        Err(e) => {
            // Installation failed - restore backup
            out.error(format!("Installation failed: {}", e));
            out.print("Restoring previous version...");

            transaction.rollback()?;
            out.success("Previous version restored successfully");

            // Clean up temp dir
            if temp_extract_dir.exists() {
                let _ = std::fs::remove_dir_all(&temp_extract_dir);
            }

            Err(e)
        }
    }
}

/// Reinstall a git-installed package at a specific recorded version.
///
/// Replay entry point used by update undo/redo. Reads the saved asset name
/// from `git_package_details`, fetches the release tagged with `version`,
/// selects the matching asset, and re-runs the git install path into the
/// existing slot. Records an install operation (not an update), so history
/// stays linear.
pub async fn reinstall_git_version(
    config: &Config,
    history: &mut History,
    package: &str,
    slot: &str,
    version: &str,
) -> Result<()> {
    let saved: Option<GitPackageMetadata> = history
        .db
        .query_row(
            "SELECT gpd.repository_url, p.version, p.source_type, gpd.asset_name, gpd.asset_format
             FROM git_package_details gpd
             JOIN packages p ON gpd.package_id = p.id
             WHERE p.name = ? AND p.slot = ? AND p.status = 'installed'
             LIMIT 1",
            rusqlite::params![package, slot],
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

    let (repo_url, _current_version, _source_type, saved_asset_name, saved_asset_format) =
        match saved {
            Some(data) => data,
            None => {
                return Err(IiError::InvalidOperation(format!(
                    "Cannot replay '{}': no git package metadata was recorded. Reinstall it with ii git:{}",
                    package, package
                )))
            }
        };
    let saved_asset_name = saved_asset_name.ok_or_else(|| {
        IiError::InvalidOperation(format!(
            "Cannot replay '{}' at version {}: no saved asset name was recorded. Reinstall the package with --reselect.",
            package, version
        ))
    })?;

    let target = parse_git_target(&format!("git:{}", repo_url))?;
    let client = GitReleaseClient::new()?;
    let release = client.fetch_version(&target, version).await?;

    let asset = select_asset_for_version(
        &release,
        &saved_asset_name,
        saved_asset_format.as_deref(),
        package,
    )?;
    if !asset.format.is_supported_install_format() {
        return Err(IiError::UnsupportedOperation(format!(
            "Cannot replay '{}': saved asset '{}' has unsupported format {:?}",
            package, asset.name, asset.format
        )));
    }

    let out = Output::new();
    out.info(format!(
        "Reinstalling {} at version {} (asset: {})",
        package, release.version, asset.name
    ));

    let options = GitInstallOptions {
        format: None,
        asset: Some(asset.name),
        prerelease: false,
        version: Some(release.version.clone()),
        arch: None,
        libc: None,
        component: None,
        link_all: false,
        create_desktop: Some(false),
    };
    crate::app::git::install::install_git_release_package_direct(
        config,
        history,
        &format!("git:{}", repo_url),
        &options,
        Some(slot),
        PromptBehavior::new(true, true),
    )
    .await
}

/// Match the recorded asset in a release for a specific version.
///
/// Mirrors the update flow's selection: exact name, then version-stripped
/// name, then same format. Fails with a clear error when no asset matches.
fn select_asset_for_version(
    release: &GitRelease,
    saved_asset_name: &str,
    saved_asset_format: Option<&str>,
    package: &str,
) -> Result<GitAsset> {
    if let Some(asset) = release.assets.iter().find(|a| a.name == saved_asset_name) {
        return Ok(asset.clone());
    }

    let strip_version = crate::infra::version_text::strip_version;
    let saved_base = strip_version(saved_asset_name);
    if let Some(asset) = release
        .assets
        .iter()
        .find(|a| strip_version(&a.name) == saved_base)
    {
        return Ok(asset.clone());
    }

    if let Some(asset) = release.assets.iter().find(|a| {
        saved_asset_format
            .map(|f| format!("{:?}", a.format) == f)
            .unwrap_or(false)
    }) {
        return Ok(asset.clone());
    }

    Err(IiError::InvalidOperation(format!(
        "Cannot replay '{}': saved asset '{}' was not found in release '{}' and no fallback asset matched.",
        package, saved_asset_name, release.version
    )))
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
        let db_conn = crate::core::db::open(&self.config.db_path)?;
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
                    "Git update undo/redo is handled by the replay workflow in app::workflow::undo; this handler only serves install/remove actions.".to_string(),
                )),
                Action::Unknown(ref s) => Err(crate::core::errors::IiError::UnsupportedOperation(
                    format!("Cannot undo unknown action '{}'", s),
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

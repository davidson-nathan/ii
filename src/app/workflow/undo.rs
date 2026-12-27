//! Undo workflow orchestration.

use crate::app::appimage::AppImageUndoHandler;
use crate::app::common::undo_handler::UndoHandler;
use crate::app::cross::CrossUndoHandler;
use crate::app::flatpak::FlatpakUndoHandler;
use crate::app::git::GitUndoHandler;
use crate::app::native::NativeUndoHandler;
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::IiError;
use crate::core::errors::Result;
use crate::core::history::{Action, History, Operation, OperationDetails};
use crate::core::source::PackageSource;

fn get_handler<'a>(source: &PackageSource, config: &'a Config) -> Box<dyn UndoHandler + 'a> {
    match source {
        PackageSource::Native => Box::new(NativeUndoHandler::new(config)),
        PackageSource::CrossDeb | PackageSource::CrossRpm | PackageSource::CrossZst => {
            Box::new(CrossUndoHandler::new(config))
        }
        PackageSource::Tar => Box::new(crate::app::tar::TarUndoHandler::new(config)),
        PackageSource::GitHub | PackageSource::GitLab => Box::new(GitUndoHandler::new(config)),
        PackageSource::AppImage => Box::new(AppImageUndoHandler::new(config)),
        PackageSource::Flatpak => Box::new(FlatpakUndoHandler::new(config)),
        PackageSource::Url | PackageSource::Language => Box::new(CrossUndoHandler::new(config)),
    }
}

/// Undo an operation by dispatching to the appropriate package handler.
pub async fn undo(
    config: &Config,
    history: &mut History,
    operation: &Operation,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    if operation.source == PackageSource::Language {
        return crate::app::language::workflow::replay(config, history, operation, false).await;
    }
    if operation.action == Action::Update {
        return apply_update(config, history, operation, false, prompt_behavior).await;
    }
    let reverse_action = operation.action.reverse()?;
    let handler = get_handler(&operation.source, config);
    handler.apply(history, operation, reverse_action).await
}

pub(crate) async fn apply_update(
    config: &Config,
    history: &mut History,
    operation: &Operation,
    redo: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let details = match operation.details.as_ref() {
        Some(OperationDetails::Update(details)) => details,
        _ => {
            return Err(IiError::InvalidOperation(format!(
                "Cannot {} update {} for '{}': the operation has no version metadata. Reinstall the required version manually.",
                if redo { "redo" } else { "undo" }, operation.id, operation.package
            )))
        }
    };

    let target_version = if redo {
        &details.to_version
    } else {
        &details.from_version
    };
    match operation.source {
        PackageSource::Native => {
            if operation.package == "system-upgrade" {
                return Err(IiError::UnsupportedOperation(format!(
                    "Cannot {} native system update {} from {} to {} as one safe transaction. Use the {} transaction history or distribution rollback tooling to select package versions individually.",
                    if redo { "redo" } else { "undo" }, operation.id, details.from_version, details.to_version,
                    details.package_manager.as_deref().unwrap_or("package manager")
                )));
            }
            let mut pm = crate::backends::native::PackageManagerExecutor::new(config)?
                .with_sudo()
                .with_animation(config.loading_animation())
                .with_auto_yes(prompt_behavior.pm_auto_yes()?);
            if config.dry_run() {
                pm = pm.with_dry_run();
            }
            pm.install_version(&operation.package, target_version, !redo)
                .await?;
            history.update_package_version(&operation.package, &operation.slot, target_version)
        }
        PackageSource::GitHub | PackageSource::GitLab => {
            crate::app::git::reinstall_git_version(
                config,
                history,
                &operation.package,
                &operation.slot,
                target_version,
            )
            .await
        }
        PackageSource::Tar => {
            crate::app::tar::update::reinstall_tar_version(
                config,
                history,
                &operation.package,
                &operation.slot,
                target_version,
                prompt_behavior,
            )
            .await
        }
        PackageSource::CrossDeb | PackageSource::CrossRpm | PackageSource::CrossZst => {
            reinstall_cross_version(
                config,
                history,
                operation,
                details,
                target_version,
                redo,
                prompt_behavior,
            )
            .await
        }
        PackageSource::AppImage => {
            let url = if redo {
                details.artifact_url.clone()
            } else {
                history
                    .latest_install_details(&operation.package, &operation.slot)?
                    .and_then(|details| match details {
                        OperationDetails::AppImage(appimage) => appimage.asset_url,
                        _ => None,
                    })
            };
            let url = url.ok_or_else(|| {
                IiError::InvalidOperation(format!(
                    "Cannot {} AppImage update {} for '{}' from {} to {}: no version-pinned asset URL was recorded (rolling source links are not replayable). Reinstall version {} manually.",
                    if redo { "redo" } else { "undo" },
                    operation.id, operation.package, details.from_version, details.to_version,
                    target_version
                ))
            })?;
            let handler = crate::app::appimage::AppImageHandler::new(
                config,
                crate::security::Security::is_root(),
                config.dry_run(),
            )
            .with_create_desktop(Some(false));
            let slot = if operation.slot == "default" {
                None
            } else {
                Some(operation.slot.as_str())
            };
            handler.install(&url, &operation.package, slot).await?;
            history.update_package_version(&operation.package, &operation.slot, target_version)
        }
        PackageSource::Flatpak => {
            let commit = if redo {
                details.flatpak_commit.as_deref()
            } else {
                details.flatpak_from_commit.as_deref()
            };
            let commit = commit.ok_or_else(|| {
                IiError::InvalidOperation(format!(
                    "Cannot {} Flatpak update {} for '{}' from {} to {}: the target Flatpak commit was not recorded. Use `flatpak remote-info --log` and `flatpak update --commit=<commit> {}` after reviewing the target commit.",
                    if redo { "redo" } else { "undo" }, operation.id, operation.package,
                    details.from_version, details.to_version, operation.package
                ))
            })?;
            let pm = crate::backends::native::PackageManagerExecutor::new(config)?
                .with_animation(config.loading_animation());
            let pm = if config.dry_run() {
                pm.with_dry_run()
            } else {
                pm
            };
            pm.update_flatpak_commit(&operation.package, commit).await?;
            history.update_package_version(&operation.package, &operation.slot, target_version)
        }
        PackageSource::Language => Err(IiError::InvalidOperation("language updates use language replay".into())),
        PackageSource::Url => Err(IiError::InvalidOperation(format!(
            "Cannot {} update {} for '{}': URL-source packages have no replayable version metadata.",
            if redo { "redo" } else { "undo" }, operation.id, operation.package
        ))),
    }
}

/// Replay a cross-distro (deb/rpm/zst) update by re-downloading the
/// version-pinned artifact and installing it with the native package
/// manager. Records no update operation, so history stays linear.
async fn reinstall_cross_version(
    config: &Config,
    history: &mut History,
    operation: &Operation,
    details: &crate::core::history::UpdateDetails,
    target_version: &str,
    redo: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let url = if redo {
        details.artifact_url.clone()
    } else {
        history
            .latest_install_details(&operation.package, &operation.slot)?
            .and_then(|details| match details {
                OperationDetails::CrossDeb(cross) => Some(cross.url),
                OperationDetails::CrossRpm(cross) => Some(cross.url),
                OperationDetails::CrossZst(cross) => Some(cross.url),
                _ => None,
            })
    };
    let url = url.ok_or_else(|| {
        IiError::InvalidOperation(format!(
            "Cannot {} {} update {} for '{}' from {} to {}: no version-pinned artifact URL was recorded. Obtain version {} and install it with the native package manager.",
            if redo { "redo" } else { "undo" }, operation.source, operation.id,
            operation.package, details.from_version, details.to_version, target_version
        ))
    })?;

    let pkg_type = match operation.source {
        PackageSource::CrossDeb => "deb",
        PackageSource::CrossRpm => "rpm",
        PackageSource::CrossZst => "zst",
        _ => unreachable!("cross source handled by caller"),
    };
    let filename = url.split('/').next_back().unwrap_or("artifact").to_string();
    let pkg_info = crate::core::models::package_info::PackageInfo {
        name: operation.package.clone(),
        version: target_version.to_string(),
        filename,
        sha256: None,
        verified_key_fingerprint: None,
        url,
        repo_name: String::new(),
        dependencies: Vec::new(),
        install_dir: None,
        launcher_path: None,
        desktop_entry_path: None,
    };
    match pkg_type {
        "deb" | "rpm" => {
            crate::app::cross::install::install_deb_or_rpm_artifact(
                config,
                pkg_type,
                &pkg_info.url,
                &pkg_info,
                prompt_behavior,
            )
            .await?;
        }
        "zst" => {
            crate::backends::cross::zst::install_zst_file(config, &pkg_info.url).await?;
        }
        _ => unreachable!("cross source handled by caller"),
    }
    history.update_package_version(&operation.package, &operation.slot, target_version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::history::UpdateDetails;
    use crate::core::time::Timestamp;

    fn update_operation(source: PackageSource) -> Operation {
        Operation {
            id: 42,
            action: Action::Update,
            package: "demo".to_string(),
            source,
            slot: "default".to_string(),
            version: Some("2.0".to_string()),
            details: Some(OperationDetails::Update(UpdateDetails {
                from_version: "1.0".to_string(),
                to_version: "2.0".to_string(),
                artifact_url: None,
                flatpak_commit: None,
                flatpak_from_commit: None,
                package_manager: None,
            })),
            timestamp: Timestamp::now(),
            success: true,
            output: None,
            undone: false,
            undone_at: None,
            undone_by_id: None,
            command: None,
        }
    }

    #[tokio::test]
    async fn cross_update_error_names_source_versions_and_recovery_version() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = Config::new().unwrap();
        config.db_path = temp.path().join("ii.db");
        let mut history = History::new(&config.db_path).unwrap();
        history.init().unwrap();
        let operation = update_operation(PackageSource::CrossDeb);

        let error = apply_update(
            &config,
            &mut history,
            &operation,
            false,
            PromptBehavior::default(),
        )
        .await
        .unwrap_err()
        .to_string();

        assert!(error.contains("Cross-DEB"), "{error}");
        assert!(error.contains("1.0"), "{error}");
        assert!(error.contains("2.0"), "{error}");
    }

    #[tokio::test]
    async fn flatpak_update_error_provides_commit_recovery_command() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = Config::new().unwrap();
        config.db_path = temp.path().join("ii.db");
        let mut history = History::new(&config.db_path).unwrap();
        history.init().unwrap();
        let operation = update_operation(PackageSource::Flatpak);

        let error = apply_update(
            &config,
            &mut history,
            &operation,
            false,
            PromptBehavior::default(),
        )
        .await
        .unwrap_err()
        .to_string();

        assert!(error.contains("flatpak remote-info --log"), "{error}");
        assert!(
            error.contains("flatpak update --commit=<commit> demo"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn appimage_update_error_requires_version_pinned_asset_url() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = Config::new().unwrap();
        config.db_path = temp.path().join("ii.db");
        let mut history = History::new(&config.db_path).unwrap();
        history.init().unwrap();
        let operation = update_operation(PackageSource::AppImage);

        let error = apply_update(
            &config,
            &mut history,
            &operation,
            false,
            PromptBehavior::default(),
        )
        .await
        .unwrap_err()
        .to_string();

        assert!(
            error.contains("no version-pinned asset URL was recorded"),
            "{error}"
        );
        assert!(error.contains("1.0"), "{error}");
    }

    #[tokio::test]
    async fn cross_redo_requires_recorded_artifact_url() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = Config::new().unwrap();
        config.db_path = temp.path().join("ii.db");
        let mut history = History::new(&config.db_path).unwrap();
        history.init().unwrap();
        let operation = update_operation(PackageSource::CrossDeb);

        let error = apply_update(
            &config,
            &mut history,
            &operation,
            true,
            PromptBehavior::default(),
        )
        .await
        .unwrap_err()
        .to_string();

        assert!(
            error.contains("no version-pinned artifact URL was recorded"),
            "{error}"
        );
        assert!(error.contains("2.0"), "{error}");
    }
}

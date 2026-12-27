//! Update command handler

use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;
use crate::core::source::{parse_source_selector, CanonicalSource, PackageSource, SourceSelector};
use std::collections::BTreeSet;

/// Validate options before any refresh, privilege request or update.
pub fn validate_update(
    packages: &[String],
    all: bool,
    check: bool,
    checksum: Option<&str>,
    insecure: bool,
) -> Result<()> {
    crate::app::workflow::build_update_request(
        packages.to_vec(),
        all,
        check,
        false,
        PromptBehavior::default(),
    )?;
    if packages.len() == 1 && packages[0] == "ii" && (insecure || checksum.is_some()) {
        return Err(IiError::ValidationError(
            "Official ii updates always require verification".into(),
        ));
    }
    if checksum.is_some()
        && (all
            || packages.len() != 1
            || matches!(
                parse_source_selector(&packages[0]),
                Some(
                    SourceSelector::SourceOnly(_)
                        | SourceSelector::Package {
                            source: CanonicalSource::Native
                                | CanonicalSource::Flatpak
                                | CanonicalSource::Language,
                            ..
                        }
                )
            ))
    {
        return Err(IiError::ValidationError(
            "--checksum requires one package target".into(),
        ));
    }
    Ok(())
}

fn refresh_sources(
    packages: &[String],
    all: bool,
    history: &History,
) -> Result<BTreeSet<&'static str>> {
    if all {
        return Ok(["sys:", "deb:", "rpm:", "tar:", "zst:"]
            .into_iter()
            .collect());
    }
    if packages.is_empty() {
        return Ok(["sys:"].into_iter().collect());
    }
    let mut sources = BTreeSet::new();
    for package in packages {
        let source = match parse_source_selector(package) {
            Some(SourceSelector::SourceOnly(source) | SourceSelector::Package { source, .. }) => {
                Some(source)
            }
            None => history
                .get_package(
                    package
                        .split_once('@')
                        .map_or(package.as_str(), |(name, _)| name),
                )?
                .and_then(|p| match p.source.parse::<PackageSource>().ok()? {
                    PackageSource::Native => Some(CanonicalSource::Native),
                    PackageSource::CrossDeb => Some(CanonicalSource::CrossDeb),
                    PackageSource::CrossRpm => Some(CanonicalSource::CrossRpm),
                    PackageSource::CrossZst => Some(CanonicalSource::CrossZst),
                    PackageSource::Tar => Some(CanonicalSource::Tar),
                    _ => None,
                }),
        };
        match source {
            Some(CanonicalSource::Native) => {
                sources.insert("sys:");
            }
            Some(CanonicalSource::CrossDeb) => {
                sources.insert("deb:");
            }
            Some(CanonicalSource::CrossRpm) => {
                sources.insert("rpm:");
            }
            Some(CanonicalSource::CrossZst) => {
                sources.insert("zst:");
            }
            Some(CanonicalSource::Tar) => {
                sources.insert("tar:");
            }
            _ => {}
        }
    }
    Ok(sources)
}

/// Update packages, optionally refreshing metadata first.
pub async fn cmd_update(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    refresh_first: bool,
    all: bool,
    check_only: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    crate::app::workflow::update::validate_update_targets(
        config,
        history,
        &packages,
        all,
        check_only,
        prompt_behavior,
    )?;
    if refresh_first && !config.dry_run() {
        for source in refresh_sources(&packages, all, history)? {
            if source == "sys:" && !crate::app::workflow::is_running_as_root() {
                if prompt_behavior.non_interactive {
                    return Err(IiError::PrivilegeError(
                        "Refreshing native metadata requires an interactive sudo session".into(),
                    ));
                }
                let pm = crate::backends::native::PackageManagerExecutor::new(config)?
                    .with_animation(config.loading_animation())
                    .with_sudo();
                pm.refresh().await?;
            } else {
                crate::app::workflow::refresh(config, prompt_behavior, Some(source.into())).await?;
            }
        }
    }

    if check_only {
        tracing::info!("Update check requested for {:?}", packages);
    }

    let result = crate::app::workflow::update(
        config,
        history,
        packages,
        all,
        check_only,
        refresh_first && !config.dry_run(),
        prompt_behavior,
    )
    .await;
    if all {
        let self_result = match crate::self_manage::managed_installation() {
            Ok(true) => {
                crate::self_manage::update_for_all(
                    crate::VERSION,
                    check_only,
                    config.dry_run(),
                    prompt_behavior.non_interactive,
                )
                .await
            }
            Ok(false) => {
                crate::cli::output::info(
                    "Skipping standalone ii update: installation is not self-managed.",
                );
                Ok(())
            }
            Err(error) => Err(error),
        };
        if let Err(error) = &self_result {
            crate::cli::output::error(format!("ii self-update failed: {error}"));
        }
        return result.and(self_result);
    }
    result
}

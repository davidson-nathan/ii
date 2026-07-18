//! Refresh workflow orchestration and output formatting.

use crate::app::common::refresher::CrossRefresher;
use crate::backends::native::PackageManagerExecutor;
use crate::cli::output::{Output, OutputStyle};
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;
use std::sync::Arc;

// ---- Output formatting types ----

#[derive(Debug, Clone, Default)]
pub struct RefreshRepositoryStatus {
    pub name: String,
    pub refreshed: bool,
    pub cached: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RefreshSummary {
    pub total: usize,
    pub refreshed: usize,
    pub cached: usize,
    pub errors: usize,
}

pub struct RefreshOutput {
    output: Output,
}

impl RefreshOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    pub fn show_repository_refresh(&self, repo_name: &str) {
        if self.output.style() == OutputStyle::Compact {
            self.output.print(format!("Refresh: {}", repo_name));
        } else {
            self.output.header(format!("Refresh: {}", repo_name));
        }
    }

    pub fn show_progress(
        &self,
        repo_name: &str,
        downloaded: u64,
        total: u64,
        speed: Option<&str>,
        eta: Option<&str>,
    ) {
        self.output
            .progress_line(repo_name, downloaded, total, speed, eta);
    }

    pub fn show_status(&self, status: &RefreshRepositoryStatus) {
        let label = refresh_status_label(status);
        if let Some(error) = &status.error {
            self.output
                .error(format!("{} {}: {}", status.name, label, error));
            return;
        }
        self.output.print(format!("{} {}", status.name, label));
    }

    pub fn show_summary(&self, summary: &RefreshSummary) {
        self.output.print(format!(
            "Refresh complete: {} total, {} updated, {} cached, {} errors",
            summary.total, summary.refreshed, summary.cached, summary.errors
        ));
    }
}

fn refresh_status_label(status: &RefreshRepositoryStatus) -> &'static str {
    if status.error.is_some() {
        "error"
    } else if status.cached {
        "cached"
    } else if status.refreshed {
        "updated"
    } else {
        "skipped"
    }
}

impl Default for RefreshOutput {
    fn default() -> Self {
        Self::new()
    }
}

// ---- Refresh type filter ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshKind {
    Native,
    Tar,
    CrossDeb,
    CrossRpm,
    CrossZst,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshSpec {
    pub kind: RefreshKind,
}

impl RefreshSpec {
    pub fn parse(raw: &str) -> Option<Self> {
        let value = raw
            .strip_prefix(':')
            .or_else(|| raw.strip_suffix(':'))
            .unwrap_or(raw);

        let kind = match value.to_ascii_lowercase().as_str() {
            "sys" | "nat" | "distro" | "system" | "native" | "apt" | "dnf" | "pac" | "pacman" => {
                RefreshKind::Native
            }
            "deb" => RefreshKind::CrossDeb,
            "rpm" => RefreshKind::CrossRpm,
            "tar" | "tarball" => RefreshKind::Tar,
            "zst" => RefreshKind::CrossZst,
            _ => return None,
        };

        Some(Self { kind })
    }
}

// ---- Workflow ----

/// Refresh package manager cache workflow
///
/// Native package manager cache (pacman -Syy, apt update, etc.) requires root.
/// Cross-distro repository metadata refresh works without root.
/// Running `sudo ii refresh` is the recommended way to refresh everything.
pub async fn refresh(
    config: &Config,
    _prompt_behavior: PromptBehavior,
    type_filter: Option<String>,
) -> Result<()> {
    let out = Output::new();

    // If a type filter is specified, only refresh that type
    if let Some(filter) = &type_filter {
        let spec = RefreshSpec::parse(filter).ok_or_else(|| {
            crate::core::errors::IiError::InvalidOperation(format!(
                "Unknown refresh type filter: '{}'. Supported: deb, rpm, tar, tarball, zst, sys (or: nat, distro, system, native, apt, dnf, pac, pacman)",
                filter
            ))
        })?;

        return refresh_by_kind(config, spec.kind).await;
    }

    // Default: refresh native PM cache + all cross-distro repos
    let mut pm = PackageManagerExecutor::new(config)?.with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Refreshing package cache");
    out.section_header("Refreshing package cache...");

    match pm.refresh().await {
        Ok(_) => {
            tracing::info!("Successfully refreshed package cache");
            out.success("Successfully refreshed package cache");
        }
        Err(e) => {
            // Don't log debug message for user interrupts (Ctrl+C)
            if !matches!(e, IiError::AbortedByUser) {
                tracing::debug!("Failed to refresh: {}", e);
            }
            return Err(e);
        }
    }

    refresh_cross_distro(config).await
}

/// Refresh only a specific type of repository
async fn refresh_by_kind(config: &Config, kind: RefreshKind) -> Result<()> {
    let out = Output::new();

    match kind {
        RefreshKind::Native => {
            let mut pm =
                PackageManagerExecutor::new(config)?.with_animation(config.loading_animation());
            if config.dry_run() {
                pm = pm.with_dry_run();
            }

            tracing::info!("Refreshing native package cache");
            out.section_header("Refreshing native package cache...");

            match pm.refresh().await {
                Ok(_) => {
                    tracing::info!("Successfully refreshed native package cache");
                    out.success("Successfully refreshed native package cache");
                    Ok(())
                }
                Err(e) => {
                    // Don't log debug message for user interrupts (Ctrl+C)
                    if !matches!(e, IiError::AbortedByUser) {
                        tracing::debug!("Failed to refresh: {}", e);
                    }
                    Err(e)
                }
            }
        }
        RefreshKind::CrossDeb
        | RefreshKind::CrossRpm
        | RefreshKind::Tar
        | RefreshKind::CrossZst => {
            let repo_type_filter = match kind {
                RefreshKind::CrossDeb => "deb",
                RefreshKind::CrossRpm => "rpm",
                RefreshKind::Tar => "tarball",
                RefreshKind::CrossZst => "zst",
                _ => unreachable!(),
            };

            tracing::info!("Refreshing {} repositories", repo_type_filter);
            out.section_header(&format!("Refreshing {} repositories...", repo_type_filter));

            let history = History::new(&config.db_path)?;
            history.init()?;
            let cross_refresher = CrossRefresher::new(Arc::new(config.clone()))?;
            let result = cross_refresher
                .refresh_by_type(&history, repo_type_filter)
                .await?;

            if result.total > 0 {
                let output = RefreshOutput::new();
                for detail in &result.details {
                    output.show_status(&RefreshRepositoryStatus {
                        name: detail.repo_name.clone(),
                        refreshed: detail.error.is_none() && !detail.cached,
                        cached: detail.cached,
                        error: detail.error.clone(),
                    });
                }
                output.show_summary(&RefreshSummary {
                    total: result.total,
                    refreshed: result.refreshed,
                    cached: result.cached,
                    errors: result.errors,
                });
            } else {
                out.info(format!("No {} repositories configured.", repo_type_filter));
            }

            Ok(())
        }
    }
}

/// Refresh all cross-distro repositories
async fn refresh_cross_distro(config: &Config) -> Result<()> {
    let history = History::new(&config.db_path)?;
    history.init()?;
    let cross_refresher = CrossRefresher::new(Arc::new(config.clone()))?;
    let result = cross_refresher.refresh_all(&history).await?;
    if result.total > 0 {
        let output = RefreshOutput::new();
        for detail in &result.details {
            output.show_status(&RefreshRepositoryStatus {
                name: detail.repo_name.clone(),
                refreshed: detail.error.is_none() && !detail.cached,
                cached: detail.cached,
                error: detail.error.clone(),
            });
        }
        output.show_summary(&RefreshSummary {
            total: result.total,
            refreshed: result.refreshed,
            cached: result.cached,
            errors: result.errors,
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_spec_parse_native_aliases() {
        assert_eq!(
            RefreshSpec::parse("sys:").unwrap().kind,
            RefreshKind::Native
        );
        assert_eq!(
            RefreshSpec::parse("nat:").unwrap().kind,
            RefreshKind::Native
        );
        assert_eq!(
            RefreshSpec::parse("distro:").unwrap().kind,
            RefreshKind::Native
        );
        assert_eq!(
            RefreshSpec::parse("system:").unwrap().kind,
            RefreshKind::Native
        );
        assert_eq!(
            RefreshSpec::parse("native:").unwrap().kind,
            RefreshKind::Native
        );
        assert_eq!(
            RefreshSpec::parse("apt:").unwrap().kind,
            RefreshKind::Native
        );
        assert_eq!(
            RefreshSpec::parse("dnf:").unwrap().kind,
            RefreshKind::Native
        );
        assert_eq!(
            RefreshSpec::parse("pac:").unwrap().kind,
            RefreshKind::Native
        );
        assert_eq!(
            RefreshSpec::parse("pacman:").unwrap().kind,
            RefreshKind::Native
        );
    }

    #[test]
    fn refresh_spec_parse_cross_aliases() {
        assert_eq!(
            RefreshSpec::parse("deb:").unwrap().kind,
            RefreshKind::CrossDeb
        );
        assert_eq!(
            RefreshSpec::parse("rpm:").unwrap().kind,
            RefreshKind::CrossRpm
        );
        assert_eq!(RefreshSpec::parse("tar:").unwrap().kind, RefreshKind::Tar);
        assert_eq!(
            RefreshSpec::parse("tarball:").unwrap().kind,
            RefreshKind::Tar
        );
        assert_eq!(
            RefreshSpec::parse("zst:").unwrap().kind,
            RefreshKind::CrossZst
        );
    }

    #[test]
    fn refresh_spec_parse_unknown_returns_none() {
        assert!(RefreshSpec::parse("unknown:").is_none());
        assert!(RefreshSpec::parse("git:").is_none());
        assert!(RefreshSpec::parse("flatpak:").is_none());
        assert!(RefreshSpec::parse("appimage:").is_none());
    }

    #[test]
    fn refresh_status_label_is_terse_and_stable() {
        assert_eq!(
            refresh_status_label(&RefreshRepositoryStatus {
                refreshed: true,
                ..Default::default()
            }),
            "updated"
        );
        assert_eq!(
            refresh_status_label(&RefreshRepositoryStatus {
                cached: true,
                ..Default::default()
            }),
            "cached"
        );
        assert_eq!(
            refresh_status_label(&RefreshRepositoryStatus {
                error: Some("failed".to_string()),
                ..Default::default()
            }),
            "error"
        );
    }
}

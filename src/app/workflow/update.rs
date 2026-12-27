//! Update workflow orchestration and output formatting.

use crate::backends::native::detect::Distro;
use crate::backends::native::PackageManagerExecutor;
use crate::cli::output::{CellColor, Column, Output, OutputStyle, Row, Table};
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History, OperationDetails, PackageInfo};
use crate::core::source::{parse_source_selector, CanonicalSource, PackageSource, SourceSelector};
use crate::infra::progress::formatter::format_size;
use rusqlite::OptionalExtension;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

// ---- Output formatting types ----

#[derive(Debug, Clone, Default)]
pub struct UpdatePackage {
    pub name: String,
    pub current_version: String,
    pub new_version: String,
    pub download_bytes: u64,
    pub install_bytes: u64,
    pub changelog_summary: Option<String>,
    pub conflict: Option<String>,
    pub dependency_change: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateSummary {
    pub update_count: usize,
    pub total_download_bytes: u64,
    pub total_install_bytes: u64,
    pub failed: usize,
}

pub struct UpdateOutput {
    output: Output,
}

impl UpdateOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    /// Format download size, showing "N/A" for unknown sizes
    fn format_download_size(bytes: u64) -> String {
        if bytes == 0 {
            "N/A".to_string()
        } else {
            format_size(bytes)
        }
    }

    pub fn show_available_updates(&self, updates: &[UpdatePackage]) {
        if updates.is_empty() {
            self.output.print("All packages are up to date.");
            return;
        }

        if self.output.style() == OutputStyle::Compact {
            for update in updates {
                self.output.print(format!(
                    "↑ {} {} -> {} {}",
                    update.name,
                    update.current_version,
                    update.new_version,
                    Self::format_download_size(update.download_bytes)
                ));
            }
            self.output
                .print(format!("Total: {} update(s)", updates.len()));
            return;
        }

        if self.output.style() == OutputStyle::Polished {
            self.output.header(format!(
                "{} {} available",
                updates.len(),
                if updates.len() == 1 {
                    "update"
                } else {
                    "updates"
                }
            ));
        } else {
            self.output.header("Available updates");
        }

        let mut table = Table::new()
            .column(Column::new("Package", 20).color(CellColor::Bold))
            .column(Column::new("Current", 16))
            .column(Column::new("Available", 16).color(CellColor::Cyan))
            .column(Column::new("Size", 12).color(CellColor::Dim));

        for update in updates {
            table = table.add_row(
                Row::new()
                    .cell(update.name.as_str())
                    .cell(update.current_version.as_str())
                    .cell(update.new_version.as_str())
                    .cell(Self::format_download_size(update.download_bytes)),
            );
        }

        self.output.table(&table);

        for update in updates {
            if let Some(changelog) = &update.changelog_summary {
                self.output
                    .print(format!(" - {} changelog: {}", update.name, changelog));
            }
            if let Some(conflict) = &update.conflict {
                self.output
                    .warning(format!("{} conflict: {}", update.name, conflict));
            }
            if let Some(dep_change) = &update.dependency_change {
                self.output.print(format!(
                    " - {} dependency changes: {}",
                    update.name, dep_change
                ));
            }
        }
    }

    pub fn show_progress(&self, step: usize, total: usize, label: &str, percent: u8) {
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
        self.output
            .print(render_stage_line(step, total, label, percent));
    }

    pub fn show_summary(&self, summary: &UpdateSummary) {
        self.output.print(format!(
            "Update total: {} package(s), download {}, install {}",
            summary.update_count,
            Self::format_download_size(summary.total_download_bytes),
            Self::format_download_size(summary.total_install_bytes)
        ));

        if summary.failed > 0 {
            self.output.warning(format!(
                "{} package(s) failed during update.",
                summary.failed
            ));
        }
    }
}

impl Default for UpdateOutput {
    fn default() -> Self {
        Self::new()
    }
}

fn render_stage_line(step: usize, total: usize, stage: &str, percent: u8) -> String {
    const WIDTH: usize = 39;
    let bounded = percent.min(100);
    let filled = (WIDTH * bounded as usize) / 100;
    let bar = crate::cli::render::progress::stage_bar(filled, WIDTH);
    format!(
        "[{}/{}] {:<24} [{}] {:>3}%",
        step, total, stage, bar, bounded
    )
}

// ---- Workflow ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UpdateKind {
    Native,
    Git,
    Tar,
    CrossDeb,
    CrossRpm,
    CrossZst,
    AppImage,
    Flatpak,
    Language,
}

impl UpdateKind {
    pub fn label(self) -> &'static str {
        update_kind_label(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateScope {
    Default,
    All,
    Sources(BTreeSet<UpdateKind>),
    Packages(Vec<PackageTarget>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateMode {
    Apply,
    CheckOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageTarget {
    pub kind: Option<UpdateKind>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRequest {
    pub scope: UpdateScope,
    pub mode: UpdateMode,
    pub prompt: PromptBehavior,
    /// True when `--refresh` already ran before this update/check.
    pub refreshed: bool,
}

pub fn build_update_request(
    packages: Vec<String>,
    all: bool,
    check: bool,
    refreshed: bool,
    prompt: PromptBehavior,
) -> Result<UpdateRequest> {
    if all && !packages.is_empty() {
        return Err(IiError::InvalidOperation(format!(
            "Package target '{}' cannot be combined with --all",
            packages[0]
        )));
    }

    let mut sources = BTreeSet::new();
    let mut targets = Vec::new();
    let mut first_source_token: Option<String> = None;
    for token in packages {
        match parse_source_selector(&token) {
            Some(SourceSelector::SourceOnly(source)) => {
                let kind = update_kind_for_source(source);
                if !sources.insert(kind) {
                    return Err(IiError::InvalidOperation(format!(
                        "Duplicate update source selector '{}'",
                        token
                    )));
                }
                if !targets.is_empty() {
                    return Err(IiError::InvalidOperation(format!(
                        "Whole-source selector '{}' cannot be mixed with package targets",
                        token
                    )));
                }
                first_source_token.get_or_insert(token);
            }
            Some(SourceSelector::Package { source, name }) => {
                if let Some(source_token) = &first_source_token {
                    return Err(IiError::InvalidOperation(format!(
                        "Package target '{}' cannot be mixed with whole-source selector '{}'",
                        token, source_token
                    )));
                }
                targets.push(PackageTarget {
                    kind: Some(update_kind_for_source(source)),
                    name,
                });
            }
            None if token.contains(':') => {
                return Err(IiError::InvalidOperation(format!(
                    "Unrecognized update selector '{}'",
                    token
                )));
            }
            None => {
                if let Some(source_token) = &first_source_token {
                    return Err(IiError::InvalidOperation(format!(
                        "Package target '{}' cannot be mixed with whole-source selector '{}'",
                        token, source_token
                    )));
                }
                targets.push(PackageTarget {
                    kind: None,
                    name: token,
                });
            }
        }
    }

    let scope = if all {
        UpdateScope::All
    } else if !sources.is_empty() {
        UpdateScope::Sources(sources)
    } else if !targets.is_empty() {
        UpdateScope::Packages(targets)
    } else {
        UpdateScope::Default
    };
    Ok(UpdateRequest {
        scope,
        mode: if check {
            UpdateMode::CheckOnly
        } else {
            UpdateMode::Apply
        },
        prompt,
        refreshed,
    })
}

fn update_kind_for_source(source: CanonicalSource) -> UpdateKind {
    match source {
        CanonicalSource::Native => UpdateKind::Native,
        CanonicalSource::Git => UpdateKind::Git,
        CanonicalSource::CrossDeb => UpdateKind::CrossDeb,
        CanonicalSource::CrossRpm => UpdateKind::CrossRpm,
        CanonicalSource::CrossZst => UpdateKind::CrossZst,
        CanonicalSource::Tar => UpdateKind::Tar,
        CanonicalSource::AppImage => UpdateKind::AppImage,
        CanonicalSource::Flatpak => UpdateKind::Flatpak,
        CanonicalSource::Language => UpdateKind::Language,
    }
}

/// Update packages according to an explicit, validated request.
pub async fn update(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    all: bool,
    check: bool,
    refreshed: bool,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let request = build_update_request(packages, all, check, refreshed, prompt_behavior)?;
    let operation = build_update_operation(history, &request)?;
    preflight_update(config, &operation)?;
    execute_update_operation(config, history, &operation, &request).await
}

async fn update_native_system(
    config: &Config,
    history: &mut History,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let is_root = crate::app::workflow::is_running_as_root();
    let out = Output::new();

    if !is_root {
        return Err(IiError::PrivilegeError(
            "Native package updates require root privileges.".to_string(),
        ));
    }

    let mut pm = PackageManagerExecutor::new(config)?
        .with_animation(config.loading_animation())
        .with_auto_yes(prompt_behavior.pm_auto_yes()?);
    if config.dry_run() {
        pm = pm.with_dry_run();
    }
    let manager = pm.package_manager_name().to_string();

    tracing::info!("Updating native system packages");
    out.section_header("Updating native system packages");
    out.info("Starting full system upgrade...");

    match pm.update().await {
        Ok(_) => {
            tracing::info!("Package lists updated successfully");
            out.info("Package lists updated successfully");
        }
        Err(e) => {
            if !matches!(e, IiError::AbortedByUser) {
                tracing::error!("Failed to update: {}", e);
            }
            return Err(e);
        }
    }

    // For package managers where update already includes upgrade (pacman, dnf), skip separate upgrade
    if !pm.update_includes_upgrade() {
        match pm.upgrade().await {
            Ok(_) => {
                history.record_update_with_context(
                    "system-upgrade",
                    PackageSource::Native,
                    "default",
                    "multiple pre-update versions",
                    "multiple updated versions",
                    None,
                    None,
                    None,
                    Some(manager.clone()),
                )?;
                tracing::info!("Successfully upgraded all packages");
                out.success("Successfully upgraded all packages");
            }
            Err(e) => {
                if !matches!(e, IiError::AbortedByUser) {
                    tracing::error!("Failed to upgrade: {}", e);
                }
                return Err(e);
            }
        }
    } else {
        history.record_update_with_context(
            "system-upgrade",
            PackageSource::Native,
            "default",
            "multiple pre-update versions",
            "multiple updated versions",
            None,
            None,
            None,
            Some(manager),
        )?;
        tracing::info!("Successfully upgraded all packages");
        out.success("Successfully upgraded all packages");
    }

    Ok(())
}

async fn update_native_target(
    config: &Config,
    history: &mut History,
    package: &str,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let mut pm = PackageManagerExecutor::new(config)?
        .with_animation(config.loading_animation())
        .with_auto_yes(prompt_behavior.pm_auto_yes()?);
    if config.dry_run() {
        pm = pm.with_dry_run();
    }
    let old_version = pm
        .get_installed_version(package)
        .await?
        .ok_or_else(|| IiError::PackageNotInstalled(package.to_string()))?;
    let manager = pm.package_manager_name().to_string();
    pm.update_package(package).await?;
    let new_version = pm.get_installed_version(package).await?.ok_or_else(|| {
        IiError::PackageOperationFailed(format!(
            "Updated '{}' but could not read its installed version; no undoable update was recorded",
            package
        ))
    })?;
    let slot = history
        .get_package(package)?
        .map(|installed| installed.slot)
        .unwrap_or_else(|| "default".to_string());
    if new_version == old_version {
        // No-op: the package manager reported no version change, so recording
        // an update would pollute history with an un-undoable no-op entry.
        return Ok(());
    }
    history.record_update_with_context(
        package,
        PackageSource::Native,
        &slot,
        &old_version,
        &new_version,
        None,
        None,
        None,
        Some(manager),
    )?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateSpec {
    pub kind: UpdateKind,
    pub package: Option<String>,
}

impl UpdateSpec {
    pub fn parse(raw: &str) -> Option<Self> {
        match parse_source_selector(raw)? {
            SourceSelector::SourceOnly(source) => Some(Self {
                kind: update_kind_for_source(source),
                package: None,
            }),
            SourceSelector::Package { source, name } => Some(Self {
                kind: update_kind_for_source(source),
                package: Some(name),
            }),
        }
    }
}

fn build_update_operation(
    history: &History,
    request: &UpdateRequest,
) -> Result<crate::app::workflow::update_operation::UpdateOperation> {
    use crate::app::workflow::update_operation::{Owner, SourceOperation, UpdateOperation};

    let mut requested: BTreeMap<UpdateKind, Vec<PackageTarget>> = BTreeMap::new();
    match &request.scope {
        UpdateScope::Default => {
            requested.insert(UpdateKind::Native, Vec::new());
        }
        UpdateScope::All => {
            for kind in all_update_kinds() {
                requested.insert(kind, Vec::new());
            }
        }
        UpdateScope::Sources(sources) => {
            for kind in sources {
                requested.insert(*kind, Vec::new());
            }
        }
        UpdateScope::Packages(targets) => {
            for target in targets {
                if target.kind == Some(UpdateKind::Language) {
                    let parsed = crate::app::language::workflow::parse(&target.name)?;
                    if crate::app::language::store::list(&history.db, Some(&parsed.ecosystem))?
                        .is_empty()
                    {
                        return Err(IiError::PackageNotInstalled(target.name.clone()));
                    }
                    requested
                        .entry(UpdateKind::Language)
                        .or_default()
                        .push(target.clone());
                    continue;
                }
                let kind = match target.kind {
                    Some(kind) => {
                        let installed = history
                            .get_package(&target.name)?
                            .ok_or_else(|| IiError::PackageNotInstalled(target.name.to_string()))?;
                        let recorded = kind_for_installed_package(history, &installed)?;
                        if recorded != Some(kind) {
                            return Err(IiError::InvalidOperation(format!(
                                "Package target '{}' is not installed from source '{}'",
                                target.name,
                                kind.label()
                            )));
                        }
                        kind
                    }
                    None => {
                        let installed = history
                            .get_package(&target.name)?
                            .ok_or_else(|| IiError::PackageNotInstalled(target.name.to_string()))?;
                        kind_for_installed_package(history, &installed)?.ok_or_else(|| {
                            IiError::InvalidOperation(format!(
                                "Package '{}' cannot be updated from its recorded source '{}'",
                                target.name, installed.source
                            ))
                        })?
                    }
                };
                requested.entry(kind).or_default().push(PackageTarget {
                    kind: Some(kind),
                    name: target.name.clone(),
                });
            }
        }
    }

    let source_wide = matches!(&request.scope, UpdateScope::All | UpdateScope::Sources(_));
    let mut groups = Vec::new();
    for (kind, mut targets) in requested {
        if source_wide && kind == UpdateKind::Language {
            targets = crate::app::language::store::list(&history.db, None)?
                .into_iter()
                .filter(|(_, default)| *default)
                .map(|(record, _)| PackageTarget {
                    kind: Some(kind),
                    name: record.target.ecosystem,
                })
                .collect();
        } else if source_wide && !matches!(kind, UpdateKind::Native | UpdateKind::Flatpak) {
            targets = matching_installed_packages(history, kind, None)?
                .into_iter()
                .map(|package| PackageTarget {
                    kind: Some(kind),
                    name: package.name,
                })
                .collect();
        }
        groups.push(SourceOperation {
            kind,
            targets,
            owner: match kind {
                UpdateKind::Native
                | UpdateKind::CrossDeb
                | UpdateKind::CrossRpm
                | UpdateKind::CrossZst => Owner::NativePm,
                UpdateKind::Flatpak => Owner::Flatpak,
                _ => Owner::Ii,
            },
            requires_root: matches!(
                kind,
                UpdateKind::Native
                    | UpdateKind::CrossDeb
                    | UpdateKind::CrossRpm
                    | UpdateKind::CrossZst
            ),
        });
    }
    Ok(UpdateOperation {
        groups,
        mode: request.mode,
    })
}

fn all_update_kinds() -> [UpdateKind; 9] {
    [
        UpdateKind::Native,
        UpdateKind::Git,
        UpdateKind::Tar,
        UpdateKind::CrossDeb,
        UpdateKind::CrossRpm,
        UpdateKind::CrossZst,
        UpdateKind::AppImage,
        UpdateKind::Flatpak,
        UpdateKind::Language,
    ]
}

fn preflight_update(
    config: &Config,
    operation: &crate::app::workflow::update_operation::UpdateOperation,
) -> Result<()> {
    if operation.mode == UpdateMode::Apply
        && operation.groups.iter().any(|group| group.requires_root)
        && !crate::app::workflow::is_running_as_root()
    {
        return Err(IiError::PrivilegeError(
            "The selected native or cross-package update scope requires root privileges."
                .to_string(),
        ));
    }

    for group in &operation.groups {
        for target in &group.targets {
            config.policy.check_package(&target.name)?;
        }
    }

    if operation
        .groups
        .iter()
        .any(|group| group.kind == UpdateKind::Native && !group.targets.is_empty())
    {
        let pm = PackageManagerExecutor::new(config)?;
        if !pm.supports_targeted_update() {
            let target = &operation
                .groups
                .iter()
                .find(|group| group.kind == UpdateKind::Native && !group.targets.is_empty())
                .expect("native target group")
                .targets[0]
                .name;
            return Err(IiError::InvalidOperation(format!(
                "Targeted native update of '{}' is unsupported: pacman partial upgrades are unsupported",
                target
            )));
        }
    }
    Ok(())
}

async fn execute_update_operation(
    config: &Config,
    history: &mut History,
    operation: &crate::app::workflow::update_operation::UpdateOperation,
    request: &UpdateRequest,
) -> Result<()> {
    use crate::app::workflow::update_operation::{
        source_result_from_count, SourceResult, UpdateOutcome,
    };

    let mut outcome = UpdateOutcome::default();
    for group in &operation.groups {
        let result = if operation.mode == UpdateMode::CheckOnly {
            check_source_group(config, history, group, request.refreshed).await
        } else {
            apply_source_group(config, history, group, request.prompt).await
        };
        match result {
            Ok(count) => {
                outcome.by_source.insert(
                    group.kind,
                    source_result_from_count(operation.mode, count, group.targets.is_empty()),
                );
            }
            Err(error) => {
                outcome.by_source.insert(
                    group.kind,
                    SourceResult {
                        failed: group.targets.len().max(1),
                        error: Some(error.to_string()),
                        ..SourceResult::default()
                    },
                );
            }
        }
    }
    outcome.render_summary();
    if operation.mode == UpdateMode::CheckOnly && Output::new().style() == OutputStyle::Polished {
        let out = Output::new();
        out.info("Check complete. No updates applied.");
        if matches!(request.scope, UpdateScope::All)
            && outcome.by_source.values().any(|r| r.pending > 0)
        {
            out.hint("Update all", "sudo ii update --all");
        }
    }
    if outcome.has_failures() {
        return Err(IiError::InvalidOperation(
            "One or more selected update sources failed; see the update summary.".to_string(),
        ));
    }
    Ok(())
}

async fn apply_source_group(
    config: &Config,
    history: &mut History,
    group: &crate::app::workflow::update_operation::SourceOperation,
    prompt_behavior: PromptBehavior,
) -> Result<usize> {
    if group.targets.is_empty() {
        // Whole-source native/flatpak runs do not expose a reliable package count.
        update_kind(config, history, group.kind, None, prompt_behavior).await?;
        return Ok(0);
    }
    for target in &group.targets {
        if target.name == "ii" && group.kind == UpdateKind::Git {
            update_self_package(config, history).await?;
            continue;
        }
        update_kind(
            config,
            history,
            group.kind,
            Some(&target.name),
            prompt_behavior,
        )
        .await?;
    }
    Ok(group.targets.len())
}

async fn check_source_group(
    config: &Config,
    history: &History,
    group: &crate::app::workflow::update_operation::SourceOperation,
    refreshed: bool,
) -> Result<usize> {
    let packages = if group.kind == UpdateKind::Language {
        use crate::app::language::{archives, catalog, store, workflow, OfficialProvider};
        let mut packages = Vec::new();
        for requested in &group.targets {
            let target = workflow::parse(&requested.name)?;
            let records = store::list(&history.db, Some(&target.ecosystem))?;
            let (record, _) = records
                .iter()
                .find(|(r, default)| {
                    target
                        .version
                        .as_deref()
                        .map_or(*default, |v| v == r.slot || v == r.artifact.version)
                })
                .ok_or_else(|| IiError::PackageNotInstalled(requested.name.clone()))?;
            if record.target.provider == OfficialProvider::Native {
                return Err(IiError::UnsupportedOperation(
                    "check system toolchains using the distribution package manager".into(),
                ));
            }
            let mut next = record.target.clone();
            next.version = if next.provider == OfficialProvider::Rustup {
                Some(next.channel.clone().unwrap_or_else(|| "stable".into()))
            } else {
                None
            };
            next.toolchain = None;
            let spec = catalog::find(&next.ecosystem).expect("stored catalog language");
            let artifact = archives::resolve(&next)?
                .resolve_version(&next, spec)
                .await?;
            if artifact.version != record.artifact.version {
                packages.push(UpdatePackage {
                    name: next.ecosystem,
                    current_version: record.artifact.version.clone(),
                    new_version: artifact.version,
                    ..UpdatePackage::default()
                });
            }
        }
        packages
    } else if group.kind == UpdateKind::Native {
        if !refreshed {
            Output::new()
                .info("Showing updates from the last refresh; use --refresh for the latest state.");
        }
        let pm = PackageManagerExecutor::new(config)?;
        pm.available_updates()
            .await?
            .into_iter()
            .map(|name| UpdatePackage {
                name,
                current_version: "installed".to_string(),
                new_version: "available".to_string(),
                ..UpdatePackage::default()
            })
            .collect()
    } else {
        let mut packages = Vec::new();
        for target in &group.targets {
            let Some(package) = history.get_package(&target.name)? else {
                continue;
            };
            if package.has_update() {
                packages.push(UpdatePackage {
                    name: package.name,
                    current_version: package.version,
                    new_version: package
                        .latest_available
                        .unwrap_or_else(|| "available".to_string()),
                    ..UpdatePackage::default()
                });
            }
        }
        packages
    };
    let out = Output::new();
    if out.style() == OutputStyle::Polished {
        out.subheader(group.kind.label());
    }
    UpdateOutput::new().show_available_updates(&packages);
    Ok(packages.len())
}

async fn update_kind(
    config: &Config,
    history: &mut History,
    kind: UpdateKind,
    package: Option<&str>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    if kind == UpdateKind::Native {
        return match package {
            Some(package) => update_native_target(config, history, package, prompt_behavior).await,
            None => update_native_system(config, history, prompt_behavior).await,
        };
    }

    if kind == UpdateKind::Language {
        if let Some(name) = package {
            return crate::app::language::workflow::update(config, history, name, prompt_behavior)
                .await;
        }
        let records = crate::app::language::store::list(&history.db, None)?;
        for (record, default) in records {
            if default {
                crate::app::language::workflow::update(
                    config,
                    history,
                    &record.target.ecosystem,
                    prompt_behavior,
                )
                .await?;
            }
        }
        return Ok(());
    }

    if kind == UpdateKind::Flatpak {
        return update_flatpak_packages(config, history, package).await;
    }

    // For tar packages, use the dedicated query function
    let installed: Vec<crate::core::history::PackageInfo> = if kind == UpdateKind::Tar {
        crate::app::tar::list_installed_tar_packages(history)?
    } else {
        matching_installed_packages(history, kind, package)?
    };

    let out = Output::new();
    if installed.is_empty() {
        let target = package.unwrap_or_else(|| update_kind_label(kind));
        out.info(format!("No installed {} packages found.", target));
        return Ok(());
    }

    // Track updated packages to prevent duplicates
    let mut updated_packages = std::collections::HashSet::new();

    for pkg in installed {
        // Create a unique key for this package (name + slot to prevent duplicates)
        let package_key = format!("{}#{}", pkg.name, pkg.slot);

        // Skip if we've already updated this package
        if !updated_packages.insert(package_key) {
            continue;
        }

        // Policy: refuse to update banned packages (hard-fail before mutation)
        if let Err(e) = config.policy.check_package(&pkg.name) {
            out.error(e.to_string());
            return Err(e);
        }

        match kind {
            UpdateKind::Git => {
                crate::app::git::update_git_package(
                    config,
                    history,
                    &pkg,
                    false,
                    false,
                    prompt_behavior,
                )
                .await?;
            }
            UpdateKind::AppImage => {
                update_appimage_package(config, history, &pkg).await?;
            }
            UpdateKind::Tar => {
                crate::app::tar::update_tar_package(config, history, &pkg, prompt_behavior).await?;
            }
            UpdateKind::CrossDeb | UpdateKind::CrossRpm | UpdateKind::CrossZst => {
                update_cross_package(config, history, &pkg).await?;
            }
            UpdateKind::Native | UpdateKind::Flatpak | UpdateKind::Language => unreachable!(),
        }
    }

    Ok(())
}

fn matching_installed_packages(
    history: &History,
    kind: UpdateKind,
    package: Option<&str>,
) -> Result<Vec<PackageInfo>> {
    let packages = history.list_packages()?;
    let mut matches = Vec::new();

    for pkg in packages {
        if let Some(name) = package {
            if pkg.name != name {
                continue;
            }
        }

        if kind_for_installed_package(history, &pkg)? == Some(kind) {
            matches.push(pkg);
        }
    }

    Ok(matches)
}

fn kind_for_installed_package(_history: &History, pkg: &PackageInfo) -> Result<Option<UpdateKind>> {
    let source = match pkg.source.parse::<PackageSource>() {
        Ok(source) => source,
        Err(_) => return Ok(None),
    };

    match source {
        PackageSource::GitHub | PackageSource::GitLab => Ok(Some(UpdateKind::Git)),
        PackageSource::AppImage => Ok(Some(UpdateKind::AppImage)),
        PackageSource::Tar => Ok(Some(UpdateKind::Tar)),
        PackageSource::CrossDeb => Ok(Some(UpdateKind::CrossDeb)),
        PackageSource::CrossRpm => Ok(Some(UpdateKind::CrossRpm)),
        PackageSource::CrossZst => Ok(Some(UpdateKind::CrossZst)),
        PackageSource::Flatpak => Ok(Some(UpdateKind::Flatpak)),
        PackageSource::Native => Ok(Some(UpdateKind::Native)),
        // Url packages don't support updates
        PackageSource::Url => Ok(None),
        PackageSource::Language => Ok(Some(UpdateKind::Language)),
    }
}

fn repository_type_for_package(history: &History, pkg: &PackageInfo) -> Result<Option<String>> {
    if pkg.repo_name.is_empty() {
        return Ok(None);
    }

    let value = history
        .db
        .query_row(
            "SELECT repo_type FROM repositories WHERE name = ? LIMIT 1",
            [&pkg.repo_name],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(IiError::DatabaseError)?;
    Ok(value)
}

async fn update_cross_package(
    config: &Config,
    history: &mut History,
    pkg: &PackageInfo,
) -> Result<()> {
    let config = std::sync::Arc::new(config.clone());
    let updater = crate::app::common::updater::CrossUpdater::new(config);
    // Resolve the target artifact before updating so its version-pinned URL
    // can be recorded for replay of the update.
    let artifact_url = updater
        .check_update_for_package(history, &pkg.name)
        .await?
        .map(|info| info.package_info.url.clone());
    let result = updater.update_package(history, &pkg.name).await?;
    let out = Output::new();
    if result.success {
        let new_version = history
            .get_package(&pkg.name)?
            .map(|installed| installed.version)
            .unwrap_or_else(|| "unknown".to_string());
        let source = pkg.source.parse::<PackageSource>().map_err(|error| {
            IiError::InvalidOperation(format!(
                "Invalid recorded source '{}': {}",
                pkg.source, error
            ))
        })?;
        if new_version != pkg.version {
            history.record_update_with_context(
                &pkg.name,
                source,
                &pkg.slot,
                &pkg.version,
                &new_version,
                artifact_url,
                None,
                None,
                Some("native package manager".to_string()),
            )?;
        }
        out.success(result.message);
    } else {
        out.error(result.message);
    }
    Ok(())
}

async fn update_flatpak_packages(
    config: &Config,
    history: &mut History,
    package: Option<&str>,
) -> Result<()> {
    if package.is_none() && which::which("flatpak").is_err() {
        Output::new().info("Skipping Flatpak updates: flatpak is not installed.");
        return Ok(());
    }

    let mut pm = PackageManagerExecutor::new(config)?.with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }
    let package_name = package.unwrap_or("flatpak");
    let old_version = history
        .get_package(package_name)?
        .map(|installed| installed.version)
        .unwrap_or_else(|| "unknown pre-update version".to_string());
    let from_commit = pm.flatpak_show_commit(package_name).await?;
    pm.update_flatpak(package, None).await?;
    let to_commit = pm.flatpak_show_commit(package_name).await?;
    history.record_update_with_context(
        package_name,
        PackageSource::Flatpak,
        "default",
        &old_version,
        "updated Flatpak commit",
        None,
        to_commit,
        from_commit,
        Some("flatpak".to_string()),
    )?;
    Ok(())
}

async fn update_appimage_package(
    config: &Config,
    history: &mut History,
    pkg: &PackageInfo,
) -> Result<()> {
    let out = Output::new();
    let Some(details) = latest_install_details(history, &pkg.name, &pkg.slot)? else {
        out.warning(format!(
            "Skipping '{}': no AppImage install metadata found.",
            pkg.name
        ));
        return Ok(());
    };

    let OperationDetails::AppImage(details) = details else {
        out.warning(format!(
            "Skipping '{}': latest install metadata is not AppImage metadata.",
            pkg.name
        ));
        return Ok(());
    };

    let installed_path = pkg
        .install_dir
        .as_deref()
        .or(details.binary_path.as_deref())
        .ok_or_else(|| {
            IiError::InvalidOperation(format!(
                "Installed AppImage path is not recorded for '{}'",
                pkg.name
            ))
        })?;
    let system_mode = pkg.install_mode == "system";
    let handler = crate::app::appimage::AppImageHandler::new(config, system_mode, config.dry_run());
    let update = handler
        .update(&details.url, &pkg.version, Path::new(installed_path))
        .await?;

    if let Some(update) = update {
        // The handler already swapped the file atomically; record the
        // resolved artifact URL so undo can re-fetch this exact version.
        history.update_package_version(&pkg.name, &pkg.slot, &update.latest_version)?;
        history.record_update_with_context(
            &pkg.name,
            PackageSource::AppImage,
            &pkg.slot,
            &update.current_version,
            &update.latest_version,
            Some(update.download_url.clone()),
            None,
            None,
            None,
        )?;
        out.success(format!(
            "Updated '{}' from {} to {}",
            pkg.name, update.current_version, update.latest_version
        ));
    } else {
        out.info(format!("'{}' is already up to date.", pkg.name));
    }

    Ok(())
}

fn latest_install_details(
    history: &History,
    package: &str,
    slot: &str,
) -> Result<Option<OperationDetails>> {
    let mut operations = history.get_package_history(package)?;
    operations.sort_by_key(|right| std::cmp::Reverse(right.id));

    for operation in operations {
        if operation.slot == slot
            && operation.success
            && matches!(
                operation.action,
                Action::Install
                    | Action::InstallSys
                    | Action::InstallCross
                    | Action::InstallGit
                    | Action::InstallAppImage
                    | Action::InstallFlatpak
            )
        {
            return Ok(operation.details);
        }
    }

    Ok(None)
}

fn update_kind_label(kind: UpdateKind) -> &'static str {
    match kind {
        UpdateKind::Native => "sys",
        UpdateKind::Git => "git",
        UpdateKind::CrossDeb => "deb",
        UpdateKind::CrossRpm => "rpm",
        UpdateKind::Tar => "tar",
        UpdateKind::CrossZst => "zst",
        UpdateKind::AppImage => "app",
        UpdateKind::Flatpak => "fpk",
        UpdateKind::Language => "lang",
    }
}

async fn update_self_package(config: &Config, history: &History) -> Result<()> {
    let out = Output::new();
    const OFFICIAL_REPO: &str = "https://github.com/nathansandev/ii";

    use crate::core::dal::{PackageBinaryRepository, PackageRepository};
    let pkg_repo = PackageRepository::new(&history.db);
    let binary_repo = PackageBinaryRepository::new(&history.db);

    let package = pkg_repo.get_by_identity("ii", "git-github", "git-github", "default")?;

    let (current_version, source, launcher_path, repo_name) = match package {
        Some(pkg) => {
            // Get the binary path
            let launcher = binary_repo.get_primary_binary_path(pkg.id).ok().flatten();
            (
                pkg.version,
                "git".to_string(),
                launcher,
                Some(pkg.source_name),
            )
        }
        None => return Err(IiError::PackageNotInstalled("ii".to_string())),
    };

    if source != "git-github" {
        return Err(IiError::InvalidOperation(
            "ii can only self-update when registered as a git-github package".to_string(),
        ));
    }

    let repository_url = if let Some(name) = repo_name {
        history
            .db
            .query_row(
                "SELECT url FROM repositories WHERE name = ? LIMIT 1",
                [name],
                |row| row.get::<_, String>(0),
            )
            .unwrap_or_else(|_| OFFICIAL_REPO.to_string())
    } else {
        OFFICIAL_REPO.to_string()
    };

    let checker = crate::app::git::UpdateChecker::new(Duration::from_secs(300))?;
    let latest = checker.check_latest(&repository_url, false).await?;
    if !matches!(
        checker.compare_versions(&current_version, &latest.version),
        crate::core::history::VersionCompare::Greater
    ) {
        out.info(format!("ii is already up to date ({})", current_version));
        return Ok(());
    }

    let release_asset =
        select_self_release_asset(&latest.release, &latest.version).ok_or_else(|| {
            IiError::PackageOperationFailed(
                "no matching release asset found for ii self-update".to_string(),
            )
        })?;
    let checksum_asset = latest
        .release
        .assets
        .iter()
        .find(|asset| asset.name.eq_ignore_ascii_case("SHA256SUMS"))
        .ok_or_else(|| {
            IiError::VerificationFailed("release checksum asset SHA256SUMS not found".to_string())
        })?;

    let mut downloader =
        crate::app::tar::downloader::TarDownloader::new(Some(config.rate_limiter.clone()));
    let verifier = crate::app::tar::verifier::TarVerifier::new();
    let checksum_text = downloader
        .download_to_string(&checksum_asset.download_url)
        .await
        .map_err(convert_tar_error)?;
    let checksum = crate::app::tar::verifier::TarVerifier::parse_shasums256(
        &checksum_text,
        &release_asset.name,
    )
    .ok_or_else(|| {
        IiError::VerificationFailed(format!(
            "checksum entry not found for release asset {}",
            release_asset.name
        ))
    })?;

    let temp = tempfile::tempdir().map_err(IiError::IoError)?;
    let archive_path = temp.path().join(&release_asset.name);
    downloader
        .download(&release_asset.download_url, &archive_path, Some(&checksum))
        .await
        .map_err(convert_tar_error)?;
    verifier
        .verify(&archive_path, &checksum)
        .map_err(convert_tar_error)?;

    let extracted_binary = extract_ii_binary_from_archive(&archive_path, temp.path())?;
    let target_binary = if let Some(path) = launcher_path {
        PathBuf::from(path)
    } else {
        std::env::current_exe().map_err(IiError::IoError)?
    };
    let transaction = replace_binary_atomically(config, &target_binary, &extracted_binary)?;

    // Record history before committing the binary swap so a database failure
    // rolls the transaction back instead of leaving the new binary installed
    // without a matching history entry.
    let record_result = (|| -> Result<()> {
        history.update_package_version("ii", "default", &latest.version)?;
        let install_path = target_binary
            .parent()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default();
        let binary_path = target_binary.to_string_lossy().to_string();
        history.upsert_git_package_metadata(
            "ii",
            "git-github",
            &repository_url,
            &latest.version,
            None,
            &install_path,
            &binary_path,
            None,
            Some(&checksum),
            true,
            None,
            None,
            "default",
        )?;
        history.record_update_with_context(
            "ii",
            PackageSource::GitHub,
            "default",
            &current_version,
            &latest.version,
            None,
            None,
            None,
            None,
        )?;
        Ok(())
    })();
    if let Err(error) = record_result {
        transaction.rollback()?;
        return Err(error);
    }
    transaction.commit()?;

    out.success(format!(
        "Updated ii from {} to {}",
        current_version, latest.version
    ));
    Ok(())
}

fn select_self_release_asset<'a>(
    release: &'a crate::app::git::GitRelease,
    version: &str,
) -> Option<&'a crate::app::git::GitAsset> {
    let suffix = match Distro::detect_simple().as_str() {
        "arch" | "manjaro" | "endeavouros" => "arch",
        "debian" | "ubuntu" | "linuxmint" | "pop" => "debian",
        "fedora" | "rhel" | "centos" | "rocky" | "alma" => "fedora",
        "opensuse" | "sles" => "opensuse",
        _ => "static",
    };

    let preferred_name = format!("ii-{}-x86_64-{}.tar.gz", version, suffix);
    let static_name = format!("ii-{}-x86_64-static.tar.gz", version);
    release
        .assets
        .iter()
        .find(|asset| asset.name == preferred_name)
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|asset| asset.name == static_name)
        })
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|asset| asset.name.contains("x86_64") && asset.name.ends_with(".tar.gz"))
        })
}

fn extract_ii_binary_from_archive(archive_path: &Path, work_dir: &Path) -> Result<PathBuf> {
    let extract_root = work_dir.join("ii-self-update");
    fs::create_dir_all(&extract_root).map_err(IiError::IoError)?;
    let installer = crate::app::tar::installer::TarInstaller::new();
    installer
        .extract(archive_path, &extract_root)
        .map_err(convert_tar_error)?;

    find_file_recursive(&extract_root, "ii", 4).ok_or_else(|| {
        IiError::PackageOperationFailed("updated ii binary was not found in archive".to_string())
    })
}

fn find_file_recursive(root: &Path, file_name: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    for entry in fs::read_dir(root).ok()? {
        let entry = entry.ok()?;
        let path = entry.path();
        if path.is_file() {
            let matches = path
                .file_name()
                .and_then(|value| value.to_str())
                .map(|value| value == file_name)
                .unwrap_or(false);
            if matches {
                return Some(path);
            }
            continue;
        }
        if path.is_dir() {
            if let Some(found) = find_file_recursive(&path, file_name, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn replace_binary_atomically(
    config: &Config,
    target_binary: &Path,
    new_binary: &Path,
) -> Result<crate::core::transaction::Transaction> {
    let id = crate::infra::random::random_uuid_v4()?;
    let temp_target = target_binary.with_extension(format!("ii-new-{id}"));
    let backup_target = target_binary.with_extension(format!("ii-prev-{id}"));

    fs::copy(new_binary, &temp_target).map_err(IiError::IoError)?;
    let mut perms = fs::metadata(&temp_target)
        .map_err(IiError::IoError)?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&temp_target, perms).map_err(IiError::IoError)?;

    let transaction_id = format!("update-self-{id}");
    let mut transaction =
        crate::core::transaction::Transaction::new(&transaction_id, &config.journal_dir)?;
    transaction.backup_existing(target_binary, &backup_target)?;
    transaction.move_path(&temp_target, target_binary)?;
    Ok(transaction)
}

fn convert_tar_error(error: crate::app::tar::TarInstallError) -> IiError {
    match error {
        crate::app::tar::TarInstallError::Ii(inner) => inner,
        crate::app::tar::TarInstallError::Io(inner) => IiError::IoError(inner),
        crate::app::tar::TarInstallError::Database(inner) => IiError::DatabaseError(inner),
        crate::app::tar::TarInstallError::Checksum(message)
        | crate::app::tar::TarInstallError::Install(message)
        | crate::app::tar::TarInstallError::InvalidMetadata(message) => {
            IiError::PackageOperationFailed(message)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(tokens: &[&str], all: bool) -> Result<UpdateRequest> {
        build_update_request(
            tokens.iter().map(|token| (*token).to_string()).collect(),
            all,
            false,
            false,
            PromptBehavior::default(),
        )
    }

    #[test]
    fn build_update_request_assigns_safe_scopes() {
        assert!(matches!(
            request(&[], false).unwrap().scope,
            UpdateScope::Default
        ));
        assert!(matches!(
            request(&[], true).unwrap().scope,
            UpdateScope::All
        ));
        assert!(matches!(
            request(&["git:bat"], false).unwrap().scope,
            UpdateScope::Packages(_)
        ));
        assert!(matches!(
            request(&["git:", "tar:"], false).unwrap().scope,
            UpdateScope::Sources(_)
        ));
    }

    #[test]
    fn build_update_request_rejects_ambiguous_or_unknown_tokens() {
        for (tokens, all, offending) in [
            (vec!["foo"], true, "foo"),
            (vec!["git:", "git:"], false, "git:"),
            (vec!["unknown:"], false, "unknown:"),
            (vec!["git:", "foo"], false, "foo"),
            (vec!["foo", "git:"], false, "git:"),
        ] {
            let error = request(&tokens, all).expect_err("request must be rejected");
            assert!(error.to_string().contains(offending), "{error}");
        }
    }

    #[test]
    fn build_update_request_preserves_check_and_prompt_modes() {
        let prompt = PromptBehavior::new(true, false);
        let request = build_update_request(Vec::new(), false, true, true, prompt).unwrap();
        assert_eq!(request.mode, UpdateMode::CheckOnly);
        assert_eq!(request.prompt, prompt);
        assert!(request.refreshed);
    }

    #[test]
    fn test_update_spec_parse_new_prefixes() {
        // Test 3-char prefixes
        assert_eq!(
            UpdateSpec::parse("app:").unwrap().kind,
            UpdateKind::AppImage
        );
        assert_eq!(UpdateSpec::parse("fpk:").unwrap().kind, UpdateKind::Flatpak);
        assert_eq!(UpdateSpec::parse("sys:").unwrap().kind, UpdateKind::Native);
        assert_eq!(UpdateSpec::parse("git:").unwrap().kind, UpdateKind::Git);
        assert_eq!(
            UpdateSpec::parse("deb:").unwrap().kind,
            UpdateKind::CrossDeb
        );
        assert_eq!(
            UpdateSpec::parse("rpm:").unwrap().kind,
            UpdateKind::CrossRpm
        );
        assert_eq!(UpdateSpec::parse("tar:").unwrap().kind, UpdateKind::Tar);
        assert_eq!(
            UpdateSpec::parse("zst:").unwrap().kind,
            UpdateKind::CrossZst
        );

        // Test with package names
        let spec = UpdateSpec::parse("app:bat").unwrap();
        assert_eq!(spec.kind, UpdateKind::AppImage);
        assert_eq!(spec.package.as_deref(), Some("bat"));

        let spec = UpdateSpec::parse("fpk:").unwrap();
        assert!(spec.package.is_none());

        // Common long forms are normalized by the shared parser.
        assert!(UpdateSpec::parse("appi:").is_none());
        assert_eq!(
            UpdateSpec::parse("appimage:").unwrap().kind,
            UpdateKind::AppImage
        );
        assert_eq!(
            UpdateSpec::parse("flatpak:").unwrap().kind,
            UpdateKind::Flatpak
        );
        assert!(UpdateSpec::parse("fp:").is_none());
        assert_eq!(
            UpdateSpec::parse("system:").unwrap().kind,
            UpdateKind::Native
        );
        assert_eq!(
            UpdateSpec::parse("native:").unwrap().kind,
            UpdateKind::Native
        );
        assert!(UpdateSpec::parse("apt:").is_none());
        assert!(UpdateSpec::parse("dnf:").is_none());
        assert!(UpdateSpec::parse("pacman:").is_none());
        assert_eq!(UpdateSpec::parse("tarball:").unwrap().kind, UpdateKind::Tar);
    }
}

#[cfg(test)]
mod output_tests {
    use super::*;

    #[test]
    fn render_stage_line_has_expected_shape() {
        let line = render_stage_line(1, 3, "Retrieving packages", 33);
        assert!(line.contains("[1/3]"));
        assert!(line.contains("Retrieving packages"));
        assert!(line.contains("33%"));
    }
}

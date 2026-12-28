//! Update workflow orchestration and output formatting.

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
use std::path::Path;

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
    crate::infra::progress::render::stage_line(step, total, stage, percent, 24)
}

// ---- Workflow ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UpdateKind {
    Native,
    Git,
    GitHub,
    GitLab,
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
    Managed,
    All,
    Sources(BTreeSet<UpdateKind>),
    Packages(Vec<PackageTarget>),
    Mixed {
        sources: BTreeSet<UpdateKind>,
        targets: Vec<PackageTarget>,
    },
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
    pub slot: Option<String>,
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
            "Package target '{}' cannot be combined with all:",
            packages[0]
        )));
    }

    let mut sources = BTreeSet::new();
    let mut targets = Vec::new();
    let mut implicit_source = None;
    for token in packages {
        let selector = parse_source_selector(&token);
        match selector {
            Some(SourceSelector::SourceOnly(source)) => {
                implicit_source.get_or_insert(token);
                sources.insert(update_kind_for_source(source));
            }
            Some(SourceSelector::Package { source, name }) if name == "*" => {
                sources.insert(update_kind_for_source(source));
            }
            Some(SourceSelector::Package { source, name }) => {
                targets.push(PackageTarget {
                    kind: Some(update_kind_for_source(source)),
                    name,
                    slot: None,
                });
            }
            None if token.contains(':') => {
                return Err(IiError::InvalidOperation(format!(
                    "Unrecognized update selector '{token}'"
                )))
            }
            None => targets.push(PackageTarget {
                kind: None,
                name: token,
                slot: None,
            }),
        }
    }
    if let Some(source) = implicit_source.filter(|_| !targets.is_empty()) {
        return Err(IiError::InvalidOperation(format!(
            "Whole-source selector '{source}' cannot be mixed with package target '{}' without an explicit source:* selector",
            targets[0].name
        )));
    }
    if sources.contains(&UpdateKind::Git)
        && (sources.contains(&UpdateKind::GitHub)
            || sources.contains(&UpdateKind::GitLab)
            || targets
                .iter()
                .any(|t| matches!(t.kind, Some(UpdateKind::GitHub | UpdateKind::GitLab))))
    {
        return Err(IiError::InvalidOperation(
            "Use git: alone or use github: and gitlab: separately".into(),
        ));
    }
    if targets.iter().any(|t| t.kind == Some(UpdateKind::Git))
        && (sources.contains(&UpdateKind::GitHub) || sources.contains(&UpdateKind::GitLab))
    {
        return Err(IiError::InvalidOperation(
            "Overlapping Git source selections".into(),
        ));
    }
    let scope = if all {
        UpdateScope::All
    } else if !sources.is_empty() && !targets.is_empty() {
        UpdateScope::Mixed { sources, targets }
    } else if !sources.is_empty() {
        UpdateScope::Sources(sources)
    } else if !targets.is_empty() {
        UpdateScope::Packages(targets)
    } else {
        UpdateScope::Managed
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
        CanonicalSource::GitHub => UpdateKind::GitHub,
        CanonicalSource::GitLab => UpdateKind::GitLab,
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
    validate_checksum_scope(config, &operation)?;
    if config.dry_run() && request.mode == UpdateMode::Apply {
        let out = Output::new();
        if operation.groups.iter().all(|group| {
            group.targets.is_empty()
                && !matches!(group.kind, UpdateKind::Native | UpdateKind::Flatpak)
        }) {
            out.info("No managed packages to update.");
        }
        for group in &operation.groups {
            if group.targets.is_empty()
                && matches!(group.kind, UpdateKind::Native | UpdateKind::Flatpak)
            {
                out.info(format!("Would update all {} packages", group.kind.label()));
            } else {
                for target in &group.targets {
                    out.info(format!(
                        "Would update {}:{}",
                        group.kind.label(),
                        target.name
                    ));
                }
            }
        }
        return Ok(());
    }
    preflight_update(config, &operation, &request.scope)?;
    execute_update_operation(config, history, &operation, &request).await
}

fn validate_checksum_scope(
    config: &Config,
    operation: &crate::app::workflow::update_operation::UpdateOperation,
) -> Result<()> {
    if config.verification.checksum.is_some()
        && (operation.groups.len() != 1
            || operation.groups[0].targets.len() != 1
            || matches!(
                operation.groups[0].kind,
                UpdateKind::Native | UpdateKind::Flatpak | UpdateKind::Language
            ))
    {
        return Err(IiError::ValidationError(
            "--checksum requires one downloadable package target".into(),
        ));
    }
    Ok(())
}

fn installed_target(
    history: &History,
    kind: UpdateKind,
    target: &PackageTarget,
) -> Result<PackageInfo> {
    matching_installed_packages(history, kind, Some(&target.name))?
        .into_iter()
        .find(|package| {
            target
                .slot
                .as_ref()
                .is_none_or(|slot| slot == &package.slot)
        })
        .ok_or_else(|| IiError::PackageNotInstalled(target.name.clone()))
}

fn resolve_git_package_name(history: &History, kind: UpdateKind, name: &str) -> Result<String> {
    if !matches!(
        kind,
        UpdateKind::Git | UpdateKind::GitHub | UpdateKind::GitLab
    ) || !name.contains('/')
    {
        return Ok(name.to_string());
    }
    let url = if name.starts_with("https://") {
        name.to_string()
    } else {
        let host = if kind == UpdateKind::GitLab {
            "gitlab.com"
        } else {
            "github.com"
        };
        format!("https://{host}/{name}")
    };
    let target = crate::app::git::parse_git_target(&format!("git:{url}"))?;
    let mut names = std::collections::BTreeSet::new();
    for package in matching_installed_packages(history, kind, None)? {
        if let Some(OperationDetails::Git(details)) =
            latest_install_details(history, &package.name, &package.slot)?
        {
            if let Ok(installed) = crate::app::git::parse_git_target(&format!(
                "git:{}",
                details.url.strip_prefix("git:").unwrap_or(&details.url)
            )) {
                if installed.host.eq_ignore_ascii_case(&target.host)
                    && installed
                        .project_path
                        .eq_ignore_ascii_case(&target.project_path)
                {
                    names.insert(package.name);
                }
            }
        }
    }
    match names.len() {
        0 => Err(IiError::PackageNotInstalled(name.to_string())),
        1 => Ok(names.into_iter().next().expect("one package")),
        _ => Err(IiError::InvalidOperation(format!(
            "Repository '{name}' matches multiple installed packages; select a package name"
        ))),
    }
}

/// Resolve package identities before refreshing metadata.
pub fn validate_update_targets(
    config: &Config,
    history: &History,
    packages: &[String],
    all: bool,
    check: bool,
    prompt: PromptBehavior,
) -> Result<()> {
    let request = build_update_request(packages.to_vec(), all, check, false, prompt)?;
    let operation = build_update_operation(history, &request)?;
    validate_checksum_scope(config, &operation)?;
    Ok(())
}

async fn update_native_system(
    config: &Config,
    history: &mut History,
    prompt_behavior: PromptBehavior,
    allow_sudo: bool,
) -> Result<()> {
    let is_root = crate::app::workflow::is_running_as_root();
    let out = Output::new();

    if !is_root && !allow_sudo {
        return Err(IiError::PrivilegeError(
            "Native package updates require root privileges.".to_string(),
        ));
    }

    let mut pm = PackageManagerExecutor::new(config)?
        .with_animation(config.loading_animation())
        .with_auto_yes(prompt_behavior.pm_auto_yes()?);
    if !is_root && allow_sudo {
        if prompt_behavior.non_interactive {
            return Err(IiError::PrivilegeError(
                "Native updates require root or an interactive sudo session".into(),
            ));
        }
        pm = pm.with_sudo();
    }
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
    if !crate::app::workflow::is_running_as_root() {
        if prompt_behavior.non_interactive {
            return Err(IiError::PrivilegeError(
                "Native updates require root or an interactive sudo session".into(),
            ));
        }
        pm = pm.with_sudo();
    }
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
        UpdateScope::Managed => {
            for kind in all_update_kinds()
                .into_iter()
                .filter(|kind| *kind != UpdateKind::Native)
            {
                requested.insert(kind, Vec::new());
            }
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
        UpdateScope::Mixed { sources, targets } => {
            for kind in sources {
                requested.insert(*kind, Vec::new());
            }
            // Explicit targets are resolved below.
            let _ = targets;
        }
        UpdateScope::Packages(_) => {}
    }
    if let UpdateScope::Packages(targets) | UpdateScope::Mixed { targets, .. } = &request.scope {
        for target in targets {
            if target.kind == Some(UpdateKind::Language) {
                let parsed = crate::app::language::workflow::parse(&target.name)?;
                if crate::app::language::store::list(&history.db, Some(&parsed.ecosystem))?
                    .is_empty()
                {
                    return Err(IiError::LanguageNotInstalled(target.name.clone()));
                }
                requested
                    .entry(UpdateKind::Language)
                    .or_default()
                    .push(target.clone());
                continue;
            }
            let kind = match target.kind {
                Some(UpdateKind::Native) => UpdateKind::Native,
                Some(kind) => kind,
                None => {
                    let name = target
                        .name
                        .split_once('@')
                        .map_or(target.name.as_str(), |(name, _)| name);
                    let installed = history
                        .get_package(name)?
                        .ok_or_else(|| IiError::PackageNotInstalled(target.name.to_string()))?;
                    kind_for_installed_package(history, &installed)?.ok_or_else(|| {
                        IiError::InvalidOperation(format!(
                            "Package '{}' cannot be updated from its recorded source '{}'",
                            target.name, installed.source
                        ))
                    })?
                }
            };
            let (name, slot) = if kind == UpdateKind::Native {
                (target.name.clone(), None)
            } else {
                let (name, requested_slot) = target
                    .name
                    .split_once('@')
                    .map_or((target.name.as_str(), None), |(name, slot)| {
                        (name, Some(slot))
                    });
                let resolved_name = resolve_git_package_name(history, kind, name)?;
                let name = resolved_name.as_str();
                let candidates = matching_installed_packages(history, kind, Some(name))?;
                let preferred = history.get_package(name)?.map(|p| p.slot);
                let package = candidates
                    .iter()
                    .find(|p| {
                        requested_slot
                            .map_or(preferred.as_deref() == Some(p.slot.as_str()), |slot| {
                                p.slot == slot
                            })
                    })
                    .or_else(|| {
                        if requested_slot.is_none() {
                            candidates.first()
                        } else {
                            None
                        }
                    })
                    .ok_or_else(|| IiError::PackageNotInstalled(target.name.clone()))?;
                (name.to_string(), Some(package.slot.clone()))
            };
            requested.entry(kind).or_default().push(PackageTarget {
                kind: Some(kind),
                name,
                slot,
            });
        }
    }

    let mut groups = Vec::new();
    for (kind, mut targets) in requested {
        let source_wide = match &request.scope {
            UpdateScope::Managed | UpdateScope::All => true,
            UpdateScope::Sources(sources) | UpdateScope::Mixed { sources, .. } => {
                sources.contains(&kind)
            }
            UpdateScope::Packages(_) => false,
        };
        if source_wide
            && matches!(kind, UpdateKind::Native | UpdateKind::Flatpak)
            && !matches!(request.scope, UpdateScope::Managed)
        {
            targets.clear();
        }
        if source_wide && kind == UpdateKind::Language {
            targets = crate::app::language::store::list(&history.db, None)?
                .into_iter()
                .filter(|(record, _)| {
                    if record.target.provider == crate::app::language::OfficialProvider::Native {
                        Output::new().info(format!(
                            "Skipping {}: managed by the distribution package manager.",
                            record.target.ecosystem
                        ));
                        false
                    } else {
                        true
                    }
                })
                .map(|(record, _)| PackageTarget {
                    kind: Some(kind),
                    name: record.target.ecosystem,
                    slot: Some(record.slot),
                })
                .collect();
        } else if source_wide
            && (!matches!(kind, UpdateKind::Native | UpdateKind::Flatpak)
                || (kind == UpdateKind::Flatpak && matches!(request.scope, UpdateScope::Managed)))
        {
            targets = matching_installed_packages(history, kind, None)?
                .into_iter()
                .map(|package| PackageTarget {
                    kind: Some(kind),
                    name: package.name,
                    slot: Some(package.slot),
                })
                .collect();
        }
        if kind == UpdateKind::Flatpak
            && targets.is_empty()
            && matches!(request.scope, UpdateScope::Managed)
        {
            continue;
        }
        let mut seen = std::collections::HashSet::new();
        targets.retain(|target| seen.insert((target.name.clone(), target.slot.clone())));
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
    _scope: &UpdateScope,
) -> Result<()> {
    for group in &operation.groups {
        for target in &group.targets {
            config.policy.check_package(&target.name)?;
        }
    }

    if operation.mode == UpdateMode::Apply
        && operation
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
        Output::new().info(format!(
            "{} {}...",
            if operation.mode == UpdateMode::Apply {
                "Updating"
            } else {
                "Checking"
            },
            group.kind.label()
        ));
        if operation.mode == UpdateMode::Apply {
            let result =
                apply_source_group(config, history, group, request.prompt, &request.scope).await;
            outcome.by_source.insert(group.kind, result);
            continue;
        }
        if !matches!(group.kind, UpdateKind::Native | UpdateKind::Flatpak) {
            let mut result = SourceResult::default();
            for target in &group.targets {
                if matches!(
                    request.scope,
                    UpdateScope::Managed
                        | UpdateScope::All
                        | UpdateScope::Sources(_)
                        | UpdateScope::Mixed { .. }
                ) && matches!(
                    group.kind,
                    UpdateKind::Git | UpdateKind::GitHub | UpdateKind::GitLab
                ) && is_running_ii_target(history, target)
                {
                    result.skipped += 1;
                    continue;
                }
                let single = crate::app::workflow::update_operation::SourceOperation {
                    targets: vec![target.clone()],
                    ..group.clone()
                };
                match check_source_group(config, history, &single, request.refreshed).await {
                    Ok(count) => {
                        result.pending += count;
                        if count == 0 {
                            result.unchanged += 1;
                        }
                    }
                    Err(error) => {
                        result.failed += 1;
                        let message = format!("{}: {}", target.name, error);
                        result.error = Some(match result.error.take() {
                            Some(previous) => format!("{previous}; {message}"),
                            None => message,
                        });
                    }
                }
            }
            outcome.by_source.insert(group.kind, result);
            continue;
        }
        let result = check_source_group(config, history, group, request.refreshed).await;
        match result {
            Ok(count) => {
                let mut result =
                    source_result_from_count(operation.mode, count, group.targets.is_empty());
                if !group.targets.is_empty() {
                    result.unchanged = group.targets.len().saturating_sub(count);
                }
                outcome.by_source.insert(group.kind, result);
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
            out.hint("Update all", "ii update all:");
        }
    }
    if outcome.has_failures() {
        return Err(IiError::OperationFailed {
            operation: "Update".into(),
            target: "selected sources".into(),
            detail: "One or more sources failed; see the update summary.".into(),
        });
    }
    Ok(())
}

async fn apply_source_group(
    config: &Config,
    history: &mut History,
    group: &crate::app::workflow::update_operation::SourceOperation,
    prompt_behavior: PromptBehavior,
    scope: &UpdateScope,
) -> crate::app::workflow::update_operation::SourceResult {
    use crate::app::workflow::update_operation::SourceResult;
    let mut result = SourceResult::default();
    if matches!(group.kind, UpdateKind::Native | UpdateKind::Flatpak) && group.targets.is_empty() {
        if group.kind == UpdateKind::Flatpak && which::which("flatpak").is_err() {
            result.skipped = 1;
            Output::new().info("Skipping Flatpak updates: flatpak is not installed.");
            return result;
        }
        let update = if group.kind == UpdateKind::Native {
            update_native_system(config, history, prompt_behavior, true).await
        } else {
            update_kind(config, history, group.kind, None, prompt_behavior).await
        };
        match update {
            Ok(()) => result.whole_source = true,
            Err(error) => {
                result.failed = 1;
                result.error = Some(error.to_string());
            }
        }
        return result;
    }
    for target in &group.targets {
        if matches!(
            group.kind,
            UpdateKind::Git | UpdateKind::GitHub | UpdateKind::GitLab
        ) && matches!(
            scope,
            UpdateScope::Managed
                | UpdateScope::All
                | UpdateScope::Sources(_)
                | UpdateScope::Mixed { .. }
        ) && is_running_ii_target(history, target)
        {
            Output::new().info(
                "Skipping the running ii binary in Git updates; standalone self-update handles it.",
            );
            result.skipped += 1;
            continue;
        }
        let before = match latest_operation_id(history) {
            Ok(id) => id,
            Err(error) => {
                result.failed += 1;
                result.error = Some(error.to_string());
                continue;
            }
        };
        let update = if group.kind == UpdateKind::Language {
            let name = match &target.slot {
                Some(slot) => format!("{}@{}", target.name, slot),
                None => target.name.clone(),
            };
            crate::app::language::workflow::update(config, history, &name, prompt_behavior).await
        } else if matches!(group.kind, UpdateKind::Native | UpdateKind::Flatpak) {
            update_kind(
                config,
                history,
                group.kind,
                Some(&target.name),
                prompt_behavior,
            )
            .await
        } else {
            match installed_target(history, group.kind, target) {
                Ok(package) => {
                    update_installed_target(config, history, group.kind, &package, prompt_behavior)
                        .await
                }
                Err(error) => Err(error),
            }
        };
        match update {
            Ok(()) => match latest_operation_id(history) {
                Ok(after) if after != before => result.updated += 1,
                Ok(_) => result.unchanged += 1,
                Err(error) => {
                    result.failed += 1;
                    result.error = Some(error.to_string());
                }
            },
            Err(error) => {
                result.failed += 1;
                let message = format!("{}: {}", target.name, error);
                result.error = Some(match result.error.take() {
                    Some(previous) => format!("{previous}; {message}"),
                    None => message,
                });
            }
        }
    }
    result
}

fn is_running_ii_target(history: &History, target: &PackageTarget) -> bool {
    if target.name != "ii" {
        return false;
    }
    installed_target(history, UpdateKind::Git, target)
        .ok()
        .and_then(|package| std::env::current_exe().ok().zip(package.install_dir))
        .and_then(|(exe, dir)| {
            Path::new(&dir)
                .canonicalize()
                .ok()
                .map(|dir| exe.starts_with(dir))
        })
        .unwrap_or(false)
}

fn latest_operation_id(history: &History) -> Result<i64> {
    history
        .db
        .query_row("SELECT COALESCE(MAX(id), 0) FROM operations", [], |row| {
            row.get(0)
        })
        .map_err(IiError::DatabaseError)
}

async fn update_installed_target(
    config: &Config,
    history: &mut History,
    kind: UpdateKind,
    package: &PackageInfo,
    prompt: PromptBehavior,
) -> Result<()> {
    config.policy.check_package(&package.name)?;
    if matches!(
        kind,
        UpdateKind::Git
            | UpdateKind::GitHub
            | UpdateKind::GitLab
            | UpdateKind::Tar
            | UpdateKind::AppImage
    ) {
        let system = is_system_installation(package);
        let root = crate::app::workflow::is_running_as_root();
        if system != root {
            return Err(IiError::PrivilegeError(if system {
                format!("System installation '{}' requires root", package.name)
            } else {
                format!(
                    "Run the update for user-local installation '{}' as its owning user",
                    package.name
                )
            }));
        }
    }
    match kind {
        UpdateKind::Git | UpdateKind::GitHub | UpdateKind::GitLab => {
            crate::app::git::update_git_package(config, history, package, false, false, prompt)
                .await
        }
        UpdateKind::Tar => {
            crate::app::tar::update_tar_package(config, history, package, prompt).await
        }
        UpdateKind::AppImage => update_appimage_package(config, history, package).await,
        UpdateKind::CrossDeb | UpdateKind::CrossRpm | UpdateKind::CrossZst => {
            if prompt.non_interactive && !crate::app::workflow::is_running_as_root() {
                return Err(IiError::PrivilegeError(
                    "Cross-package updates require an interactive privileged package-manager operation".into(),
                ));
            }
            if history
                .get_package(&package.name)?
                .is_some_and(|p| p.id != package.id)
            {
                return Err(IiError::UnsupportedOperation(
                    "Cross-package updates currently require the default slot".into(),
                ));
            }
            update_cross_package(config, history, package).await
        }
        _ => unreachable!(),
    }
}

fn is_system_installation(package: &PackageInfo) -> bool {
    package.install_mode == "system"
        || package.install_dir.as_deref().is_some_and(|path| {
            Path::new(path).starts_with("/opt/ii") || Path::new(path).starts_with("/usr/local")
        })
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
            let name = match &requested.slot {
                Some(slot) => format!("{}@{}", requested.name, slot),
                None => requested.name.clone(),
            };
            let target = workflow::parse(&name)?;
            let records = store::list(&history.db, Some(&target.ecosystem))?;
            let (record, _) = records
                .iter()
                .find(|(r, default)| {
                    target
                        .version
                        .as_deref()
                        .map_or(*default, |v| v == r.slot || v == r.artifact.version)
                })
                .ok_or_else(|| IiError::LanguageNotInstalled(name.clone()))?;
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
            crate::cli::output::info(format!("Checking latest version of {name}..."));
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
            .filter(|name| {
                group.targets.is_empty() || group.targets.iter().any(|target| &target.name == name)
            })
            .map(|name| UpdatePackage {
                name,
                current_version: "installed".to_string(),
                new_version: "available".to_string(),
                ..UpdatePackage::default()
            })
            .collect()
    } else if group.kind == UpdateKind::Flatpak {
        check_flatpak_updates(group).await?
    } else {
        let mut packages = Vec::new();
        for target in &group.targets {
            let package = installed_target(history, group.kind, target)?;
            if let Some(update) =
                check_installed_target(config, history, group.kind, &package).await?
            {
                packages.push(update);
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

async fn check_installed_target(
    config: &Config,
    history: &History,
    kind: UpdateKind,
    package: &PackageInfo,
) -> Result<Option<UpdatePackage>> {
    use crate::core::history::{compare_versions, VersionCompare};
    let latest = match kind {
        UpdateKind::Git | UpdateKind::GitHub | UpdateKind::GitLab => {
            let Some(OperationDetails::Git(details)) =
                latest_install_details(history, &package.name, &package.slot)?
            else {
                return Err(IiError::InvalidOperation(format!(
                    "Missing Git metadata for '{}'",
                    package.name
                )));
            };
            crate::app::git::UpdateChecker::new(std::time::Duration::from_secs(300))?
                .check_latest(&details.url, false)
                .await?
                .version
        }
        UpdateKind::Tar => {
            let repo = crate::core::dal::repository::RepositoryManager::new(&history.db)
                .get_by_name(&package.repo_name)?
                .filter(|repo| repo.enabled)
                .ok_or_else(|| {
                    IiError::InvalidOperation(format!(
                        "Repository '{}' is unavailable",
                        package.repo_name
                    ))
                })?;
            let config = crate::app::tar::common::repo_to_config(&repo)?;
            crate::backends::tarball::TarballHandler
                .find_package(&config, &repo.name, &package.name)
                .await?
                .ok_or_else(|| {
                    IiError::PackageNotFoundInRepo(package.name.clone(), repo.name.clone())
                })?
                .version
        }
        UpdateKind::AppImage => {
            let Some(OperationDetails::AppImage(details)) =
                latest_install_details(history, &package.name, &package.slot)?
            else {
                return Err(IiError::InvalidOperation(format!(
                    "Missing AppImage metadata for '{}'",
                    package.name
                )));
            };
            let handler = crate::app::appimage::AppImageHandler::new(
                config,
                is_system_installation(package),
                true,
            );
            return Ok(handler
                .check_for_update(&package.version, &details.url)
                .await?
                .map(|info| UpdatePackage {
                    name: package.name.clone(),
                    current_version: package.version.clone(),
                    new_version: info.latest_version,
                    ..UpdatePackage::default()
                }));
        }
        UpdateKind::CrossDeb | UpdateKind::CrossRpm | UpdateKind::CrossZst => {
            if history
                .get_package(&package.name)?
                .is_some_and(|p| p.id != package.id)
            {
                return Err(IiError::UnsupportedOperation(
                    "Cross-package checks currently require the default slot".into(),
                ));
            }
            let updater =
                crate::app::common::updater::CrossUpdater::new(std::sync::Arc::new(config.clone()));
            let Some(info) = updater
                .check_update_for_package(history, &package.name)
                .await?
            else {
                return Ok(None);
            };
            info.latest_version
        }
        _ => unreachable!(),
    };
    Ok(
        (compare_versions(&package.version, &latest) == VersionCompare::Greater).then(|| {
            UpdatePackage {
                name: package.name.clone(),
                current_version: package.version.clone(),
                new_version: latest,
                ..UpdatePackage::default()
            }
        }),
    )
}

async fn check_flatpak_updates(
    group: &crate::app::workflow::update_operation::SourceOperation,
) -> Result<Vec<UpdatePackage>> {
    if which::which("flatpak").is_err() && group.targets.is_empty() {
        return Ok(Vec::new());
    }
    let output = tokio::process::Command::new("flatpak")
        .args(["remote-ls", "--updates", "--columns=application,version"])
        .output()
        .await?;
    if !output.status.success() {
        return Err(IiError::PackageOperationFailed(
            String::from_utf8_lossy(&output.stderr).trim().into(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut columns = line.split('\t');
            let name = columns.next()?.trim();
            if name.is_empty()
                || (!group.targets.is_empty() && !group.targets.iter().any(|t| t.name == name))
            {
                return None;
            }
            Some(UpdatePackage {
                name: name.into(),
                current_version: "installed".into(),
                new_version: columns
                    .next()
                    .filter(|v| !v.is_empty())
                    .unwrap_or("available")
                    .into(),
                ..UpdatePackage::default()
            })
        })
        .collect())
}

async fn update_kind(
    config: &Config,
    history: &mut History,
    kind: UpdateKind,
    package: Option<&str>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    match (kind, package) {
        (UpdateKind::Native, Some(package)) => {
            update_native_target(config, history, package, prompt_behavior).await
        }
        (UpdateKind::Native, None) => {
            update_native_system(config, history, prompt_behavior, false).await
        }
        (UpdateKind::Flatpak, package) => update_flatpak_packages(config, history, package).await,
        _ => Err(IiError::InvalidOperation(
            "Expected a native or Flatpak operation".into(),
        )),
    }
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

        let matches_kind = match kind {
            UpdateKind::GitHub => pkg.source.parse::<PackageSource>() == Ok(PackageSource::GitHub),
            UpdateKind::GitLab => pkg.source.parse::<PackageSource>() == Ok(PackageSource::GitLab),
            _ => kind_for_installed_package(history, &pkg)? == Some(kind),
        };
        if matches_kind {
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
        return Err(IiError::PackageOperationFailed(result.message));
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
    let system_mode = is_system_installation(pkg);
    let handler = crate::app::appimage::AppImageHandler::new(config, system_mode, config.dry_run());
    let update = handler
        .update(&details.url, &pkg.version, Path::new(installed_path))
        .await?;

    if let Some(update) = update {
        if config.dry_run() {
            return Ok(());
        }
        // The handler already swapped the file atomically; record the
        // resolved artifact URL so undo can re-fetch this exact version.
        history.update_package_version(&pkg.name, &pkg.slot, &update.latest_version)?;
        let id = history.record_update_with_context(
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
        if let Some(proof) = update.provenance {
            history.record_verification(id, &proof)?;
        }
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
        UpdateKind::GitHub => "github",
        UpdateKind::GitLab => "gitlab",
        UpdateKind::CrossDeb => "deb",
        UpdateKind::CrossRpm => "rpm",
        UpdateKind::Tar => "tar",
        UpdateKind::CrossZst => "zst",
        UpdateKind::AppImage => "app",
        UpdateKind::Flatpak => "fpk",
        UpdateKind::Language => "lang",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosted_git_scopes_select_only_the_requested_provider() {
        let temp = tempfile::tempdir().unwrap();
        let history = History::new(&temp.path().join("ii.db")).unwrap();
        history.init().unwrap();
        for (name, source) in [("hub", "git-github"), ("lab", "git-gitlab")] {
            history.db.execute(
                "INSERT INTO packages (name, version, source_type, source_name, install_mode, slot, install_path) VALUES (?1, '1.0', ?2, ?2, 'user', 'default', '/tmp/example')",
                rusqlite::params![name, source],
            ).unwrap();
        }
        for (selector, names) in [
            ("git:", vec!["hub", "lab"]),
            ("github:", vec!["hub"]),
            ("gitlab:", vec!["lab"]),
        ] {
            let operation =
                build_update_operation(&history, &request(&[selector], false).unwrap()).unwrap();
            let mut actual: Vec<_> = operation.groups[0]
                .targets
                .iter()
                .map(|t| t.name.as_str())
                .collect();
            actual.sort();
            assert_eq!(actual, names);
        }
        assert!(request(&["git:", "github:"], false).is_err());
        assert!(
            build_update_operation(&history, &request(&["github:lab"], false).unwrap()).is_err()
        );
    }

    #[test]
    fn all_preserves_each_installed_slot_and_targeted_tar_stays_scoped() {
        let temp = tempfile::tempdir().unwrap();
        let history = History::new(&temp.path().join("ii.db")).unwrap();
        history.init().unwrap();
        for (name, slot) in [
            ("alpha", "default"),
            ("alpha", "nightly"),
            ("beta", "default"),
        ] {
            history.db.execute(
                "INSERT INTO packages (name, version, source_type, source_name, install_mode, slot, install_path)
                 VALUES (?1, '1.0', 'tar', 'repo', 'user', ?2, '/tmp/example')",
                rusqlite::params![name, slot],
            ).unwrap();
        }
        let all = build_update_operation(&history, &request(&[], true).unwrap()).unwrap();
        let tar = all
            .groups
            .iter()
            .find(|group| group.kind == UpdateKind::Tar)
            .unwrap();
        assert_eq!(tar.targets.len(), 3);
        let target = tar
            .targets
            .iter()
            .find(|t| t.name == "alpha" && t.slot.as_deref() == Some("nightly"))
            .unwrap();
        let installed = installed_target(&history, UpdateKind::Tar, target).unwrap();
        assert_eq!(
            (installed.name.as_str(), installed.slot.as_str()),
            ("alpha", "nightly")
        );

        let targeted =
            build_update_operation(&history, &request(&["tar:beta"], false).unwrap()).unwrap();
        assert_eq!(targeted.groups.len(), 1);
        assert_eq!(targeted.groups[0].targets.len(), 1);
        assert_eq!(targeted.groups[0].targets[0].name, "beta");
    }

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
            UpdateScope::Managed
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
            (vec!["unknown:"], false, "unknown:"),
            (vec!["git:", "foo"], false, "foo"),
            (vec!["foo", "git:"], false, "git:"),
        ] {
            let error = request(&tokens, all).expect_err("request must be rejected");
            assert!(error.to_string().contains(offending), "{error}");
        }
    }

    #[test]
    fn explicit_whole_sources_can_mix_with_targets() {
        let mixed = request(&["git:*", "deb:firefox", "deb:chromium"], false).unwrap();
        assert!(
            matches!(mixed.scope, UpdateScope::Mixed { sources, targets }
            if sources.contains(&UpdateKind::Git) && targets.len() == 2)
        );
        assert!(request(&["git:", "deb:firefox"], false).is_err());
        assert!(request(&["git:foo", "deb:"], false).is_err());
        assert!(matches!(request(&["git:", "git:"], false).unwrap().scope,
            UpdateScope::Sources(sources) if sources.len() == 1));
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
    fn default_check_and_update_select_managed_sources() {
        let prompt = PromptBehavior::default();
        let check = build_update_request(Vec::new(), false, true, false, prompt).unwrap();
        let update = build_update_request(Vec::new(), false, false, false, prompt).unwrap();
        let all = build_update_request(Vec::new(), true, true, false, prompt).unwrap();
        assert_eq!(check.scope, UpdateScope::Managed);
        assert_eq!(check.mode, UpdateMode::CheckOnly);
        assert_eq!(update.scope, UpdateScope::Managed);
        assert_eq!(update.mode, UpdateMode::Apply);
        assert_eq!(all.scope, UpdateScope::All);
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
        for selector in ["apt:", "dnf:", "pac:", "pacman:", "zypper:", "apk:"] {
            assert_eq!(
                UpdateSpec::parse(selector).unwrap().kind,
                UpdateKind::Native
            );
        }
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

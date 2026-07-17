//! Update workflow orchestration and output formatting.

use crate::backends::native::detect::Distro;
use crate::backends::native::PackageManagerExecutor;
use crate::cli::output::{CellColor, Column, Output, Row, Table};
use crate::cli::prompts::{self, PromptBehavior};
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History, OperationDetails, PackageInfo};
use crate::core::source::PackageSource;
use crate::infra::progress::formatter::format_size;
use rusqlite::OptionalExtension;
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

        self.output.separator_with('=', 80);
        self.output.print("Available Updates");
        self.output.separator_with('=', 80);

        let mut table = Table::new()
            .column(Column::new("Package", 20).color(CellColor::Cyan))
            .column(Column::new("Current", 16))
            .column(Column::new("New", 16))
            .column(Column::new("Size", 12).color(CellColor::Yellow));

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
        self.output
            .print(render_stage_line(step, total, label, percent));
    }

    pub fn show_summary(&self, summary: &UpdateSummary) {
        self.output.separator_with('=', 80);
        self.output.print("Summary");
        self.output.separator_with('=', 80);
        self.output.print(format!(
            "Updates available:    {} packages",
            summary.update_count
        ));
        self.output.print(format!(
            "Total download:       {}",
            Self::format_download_size(summary.total_download_bytes)
        ));
        self.output.print(format!(
            "Total install:        {}",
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
    let bar = format!("{}{}", "#".repeat(filled), "-".repeat(WIDTH - filled));
    format!(
        "[{}/{}] {:<24} [{}] {:>3}%",
        step, total, stage, bar, bounded
    )
}

// ---- Workflow ----

/// Update all packages workflow
pub async fn update(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    // Pre-flight package policy: refuse to update banned packages
    if !config.policy.is_empty() && !packages.is_empty() {
        let specs: Vec<&str> = packages.iter().map(|s| s.as_str()).collect();
        if let Err(e) = config.policy.check_plan(&specs, &[]) {
            let out = Output::new();
            out.error(e.to_string());
            return Err(e);
        }
    }

    if !packages.is_empty() {
        return update_selected_packages(config, history, packages, prompt_behavior).await;
    }

    update_all_package_types(config, history, prompt_behavior).await
}

async fn update_native_system(
    config: &Config,
    history: &mut History,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let is_root = crate::app::workflow::is_running_as_root();
    let out = Output::new();

    if !is_root {
        out.error("Cannot update native packages: root privileges required.");
        out.info("Run with sudo:  sudo ii refresh");
        return Ok(());
    }

    let mut pm = PackageManagerExecutor::new(config)?.with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Updating all packages");
    out.section_header("Updating all packages");
    out.info("Starting full system upgrade...");

    let update_targets = vec!["all installed packages".to_string()];
    if !prompts::confirm_update(
        &update_targets,
        prompt_behavior.auto_yes,
        prompt_behavior.no_confirm,
    )? {
        tracing::warn!("Update cancelled by user.");
        out.warning("Update cancelled by user.");
        return Ok(());
    }

    match pm.update().await {
        Ok(_) => {
            tracing::info!("Package lists updated successfully");
            out.info("Package lists updated successfully");
        }
        Err(e) => {
            if !matches!(e, IiError::AbortedByUser) {
                tracing::error!("Failed to update: {}", e);
            }
            out.error(format!("Failed to update: {}", e));
            return Err(e);
        }
    }

    // For package managers where update already includes upgrade (pacman, dnf), skip separate upgrade
    if !pm.update_includes_upgrade() {
        match pm.upgrade().await {
            Ok(_) => {
                history.record_update("system-upgrade", None)?;
                tracing::info!("Successfully upgraded all packages");
                out.success("Successfully upgraded all packages");
            }
            Err(e) => {
                if !matches!(e, IiError::AbortedByUser) {
                    tracing::error!("Failed to upgrade: {}", e);
                }
                out.error(format!("Failed to upgrade: {}", e));
                return Err(e);
            }
        }
    } else {
        history.record_update("system-upgrade", None)?;
        tracing::info!("Successfully upgraded all packages");
        out.success("Successfully upgraded all packages");
    }

    Ok(())
}

async fn update_selected_packages(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let out = Output::new();
    if !prompts::confirm_update(
        &packages,
        prompt_behavior.auto_yes,
        prompt_behavior.no_confirm,
    )? {
        out.warning("Update cancelled by user.");
        return Ok(());
    }

    for package in packages {
        match UpdateSpec::parse(&package) {
            Some(spec) => update_by_spec(config, history, spec, prompt_behavior).await?,
            None if package == "ii" => update_self_package(config, history).await?,
            None => update_installed_package(config, history, &package, prompt_behavior).await?,
        }
    }

    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateKind {
    Native,
    Git,
    Tar,
    CrossDeb,
    CrossRpm,
    CrossZst,
    AppImage,
    Flatpak,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateSpec {
    pub kind: UpdateKind,
    pub package: Option<String>,
}

impl UpdateSpec {
    pub fn parse(raw: &str) -> Option<Self> {
        let (kind_raw, package) = if let Some(kind) = raw.strip_prefix(':') {
            (kind, "")
        } else {
            raw.split_once(':')?
        };

        let kind = match kind_raw.to_ascii_lowercase().as_str() {
            "sys" => UpdateKind::Native,
            "git" => UpdateKind::Git,
            "deb" => UpdateKind::CrossDeb,
            "rpm" => UpdateKind::CrossRpm,
            "tar" => UpdateKind::Tar,
            "zst" => UpdateKind::CrossZst,
            "app" => UpdateKind::AppImage,
            "fpk" => UpdateKind::Flatpak,
            _ => return None,
        };

        Some(Self {
            kind,
            package: if package.is_empty() {
                None
            } else {
                Some(package.to_string())
            },
        })
    }
}

async fn update_all_package_types(
    config: &Config,
    history: &mut History,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let out = Output::new();
    out.section_header("Updating all package types");

    let targets = vec![
        "git packages".to_string(),
        "app packages".to_string(),
        "tar/zst packages".to_string(),
        "deb packages".to_string(),
        "rpm packages".to_string(),
        "fpk packages".to_string(),
        "sys packages".to_string(),
    ];
    if !prompts::confirm_update(
        &targets,
        prompt_behavior.auto_yes,
        prompt_behavior.no_confirm,
    )? {
        out.warning("Update cancelled by user.");
        return Ok(());
    }

    update_kind(config, history, UpdateKind::Git, None, prompt_behavior).await?;
    update_kind(config, history, UpdateKind::AppImage, None, prompt_behavior).await?;
    update_kind(config, history, UpdateKind::Tar, None, prompt_behavior).await?;
    update_kind(config, history, UpdateKind::CrossZst, None, prompt_behavior).await?;
    update_kind(config, history, UpdateKind::CrossDeb, None, prompt_behavior).await?;
    update_kind(config, history, UpdateKind::CrossRpm, None, prompt_behavior).await?;
    update_kind(config, history, UpdateKind::Flatpak, None, prompt_behavior).await?;
    update_native_system(config, history, PromptBehavior::new(true, false)).await?;

    Ok(())
}

async fn update_by_spec(
    config: &Config,
    history: &mut History,
    spec: UpdateSpec,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let prompt_behavior = if spec.kind == UpdateKind::Native {
        PromptBehavior::new(true, false)
    } else {
        prompt_behavior
    };

    update_kind(
        config,
        history,
        spec.kind,
        spec.package.as_deref(),
        prompt_behavior,
    )
    .await
}

async fn update_kind(
    config: &Config,
    history: &mut History,
    kind: UpdateKind,
    package: Option<&str>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    if kind == UpdateKind::Native {
        return update_native_system(config, history, prompt_behavior).await;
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
            UpdateKind::Native | UpdateKind::Flatpak => unreachable!(),
        }
    }

    Ok(())
}

async fn update_installed_package(
    config: &Config,
    history: &mut History,
    package: &str,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let installed = history
        .get_package(package)?
        .ok_or_else(|| IiError::PackageNotInstalled(package.to_string()))?;

    let kind = kind_for_installed_package(history, &installed)?.ok_or_else(|| {
        IiError::InvalidOperation(format!(
            "Package '{}' cannot be updated by ii from its recorded source '{}'.",
            package, installed.source
        ))
    })?;

    update_kind(config, history, kind, Some(package), prompt_behavior).await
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
    let result = updater.update_package(history, &pkg.name).await?;
    let out = Output::new();
    if result.success {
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
    pm.update_flatpak(package, None).await?;
    history.record_update(package.unwrap_or("flatpak"), None)?;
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
        history.update_package_version(&pkg.name, &pkg.slot, &update.latest_version)?;
        history.record_update(
            &pkg.name,
            Some(&format!(
                "{} -> {}",
                update.current_version, update.latest_version
            )),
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
    replace_binary_atomically(&target_binary, &extracted_binary)?;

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
    history.record_update(
        "ii",
        Some(&format!("{} -> {}", current_version, latest.version)),
    )?;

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

fn replace_binary_atomically(target_binary: &Path, new_binary: &Path) -> Result<()> {
    let temp_target = target_binary.with_extension("ii.new");
    let backup_target = target_binary.with_extension("ii.backup");

    fs::copy(new_binary, &temp_target).map_err(IiError::IoError)?;
    let mut perms = fs::metadata(&temp_target)
        .map_err(IiError::IoError)?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&temp_target, perms).map_err(IiError::IoError)?;

    if target_binary.exists() {
        fs::copy(target_binary, &backup_target).map_err(IiError::IoError)?;
    }

    if let Err(error) = fs::rename(&temp_target, target_binary) {
        if backup_target.exists() {
            let _ = fs::rename(&backup_target, target_binary);
        }
        return Err(IiError::IoError(error));
    }

    if backup_target.exists() {
        let _ = fs::remove_file(backup_target);
    }
    Ok(())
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

        // Test old aliases are rejected
        assert!(UpdateSpec::parse("appi:").is_none());
        assert!(UpdateSpec::parse("appimage:").is_none());
        assert!(UpdateSpec::parse("flatpak:").is_none());
        assert!(UpdateSpec::parse("fp:").is_none());
        assert!(UpdateSpec::parse("system:").is_none());
        assert!(UpdateSpec::parse("native:").is_none());
        assert!(UpdateSpec::parse("apt:").is_none());
        assert!(UpdateSpec::parse("dnf:").is_none());
        assert!(UpdateSpec::parse("pacman:").is_none());
        assert!(UpdateSpec::parse("tarball:").is_none());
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

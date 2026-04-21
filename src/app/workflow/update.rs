//! Update workflow orchestration and output formatting.

use crate::backends::native::detect::Distro;
use crate::backends::native::PackageManagerExecutor;
use crate::cli::output::{CellColor, Column, Output, Row, Table};
use crate::cli::prompts::{self, PromptBehavior};
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;
use crate::infra::progress::formatter::format_size;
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
    history: &History,
    packages: Vec<String>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    if !packages.is_empty() {
        return update_selected_packages(config, history, packages, prompt_behavior).await;
    }

    let mut pm = PackageManagerExecutor::new(config)?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    let out = Output::new();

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
            tracing::error!("Failed to update: {}", e);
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
                tracing::error!("Failed to upgrade: {}", e);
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
    history: &History,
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
        if package == "ii" {
            update_self_package(config, history).await?;
        } else {
            return Err(IiError::InvalidOperation(format!(
                "package-targeted updates currently support only 'ii'. Use 'ii cross update {0}' for cross packages or 'ii update' for full system upgrades.",
                package
            )));
        }
    }

    Ok(())
}

async fn update_self_package(config: &Config, history: &History) -> Result<()> {
    let out = Output::new();
    const OFFICIAL_REPO: &str = "https://github.com/nathansandev/ii";

    let installed = history.db.query_row(
        "SELECT version, source, launcher_path, repo_name
         FROM installed_packages
         WHERE name = 'ii' AND slot = 'default'
         LIMIT 1",
        [],
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        },
    );

    let (current_version, source, launcher_path, repo_name) = match installed {
        Ok(value) => value,
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            return Err(IiError::PackageNotInstalled("ii".to_string()))
        }
        Err(error) => return Err(IiError::DatabaseError(error)),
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

    history.update_package_version("ii", &latest.version)?;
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
mod output_tests {
    use super::*;

    #[test]
    fn render_stage_line_has_expected_shape() {
        let line = render_stage_line(1, 3, "Retrieving packages", 33);
        assert!(line.contains("[1/3]"));
        assert!(line.contains("Retrieving packages"));
        assert!(line.contains("33%"));
    }

    #[test]
    fn update_summary_defaults_to_zero() {
        let summary = UpdateSummary::default();
        assert_eq!(summary.update_count, 0);
        assert_eq!(summary.total_download_bytes, 0);
        assert_eq!(summary.total_install_bytes, 0);
        assert_eq!(summary.failed, 0);
    }

    #[test]
    fn update_package_defaults_to_empty_versions() {
        let pkg = UpdatePackage::default();
        assert!(pkg.current_version.is_empty());
        assert!(pkg.new_version.is_empty());
    }
}

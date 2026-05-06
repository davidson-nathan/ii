use std::path::PathBuf;

use rusqlite::{params, Connection};
use tempfile::tempdir;

use crate::app::tar::cleanup::SlotCleanup;
use crate::app::tar::downloader::TarDownloader;
use crate::app::tar::installer::TarInstaller;
use crate::app::tar::registry::ToolRegistry;
use crate::app::tar::runner::SlotRunner;
use crate::app::tar::slot_manager::SlotManager;
use crate::app::tar::verifier::TarVerifier;
use crate::app::tar::{TarInstallConfig, TarInstallError};
use crate::app::AppState;
use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::cli::TarAction;
use crate::core::errors::{IiError, Result};
use crate::core::tar_manifest::TarManifest;

pub async fn cmd_tar(
    app_state: &AppState,
    action: TarAction,
    _prompt_behavior: PromptBehavior,
) -> Result<()> {
    match action {
        TarAction::Install {
            package,
            version,
            slot,
            url,
            checksum,
            checksum_url,
            no_default,
        } => {
            let request = InstallRequest {
                package: &package,
                version: &version,
                slot: slot.as_deref(),
                url: url.as_deref(),
                checksum: checksum.as_deref(),
                checksum_url: checksum_url.as_deref(),
                no_default,
            };
            install_tar_package(app_state, request).await
        }
        TarAction::List { package } => list_tar_packages(app_state, package.as_deref()),
        TarAction::Run { package, args } => run_tar_package(app_state, &package, &args),
        TarAction::Default { package, slot } => set_default_slot(app_state, &package, &slot),
        TarAction::Cleanup { package, slot } => cleanup_tar_slots(app_state, package, slot),
    }
}

struct InstallRequest<'a> {
    package: &'a str,
    version: &'a str,
    slot: Option<&'a str>,
    url: Option<&'a str>,
    checksum: Option<&'a str>,
    checksum_url: Option<&'a str>,
    no_default: bool,
}

async fn install_tar_package(app_state: &AppState, request: InstallRequest<'_>) -> Result<()> {
    let package = request.package;
    let version = request.version;
    let slot = request.slot;
    let url = request.url;
    let checksum = request.checksum;
    let checksum_url = request.checksum_url;
    let no_default = request.no_default;

    let out = Output::new();
    let db = Connection::open(&app_state.config.db_path).map_err(IiError::DatabaseError)?;
    let slot_name = slot
        .map(ToString::to_string)
        .unwrap_or_else(|| infer_slot_name(version));

    let slot_count: i64 = db.query_row(
        "SELECT COUNT(*) FROM tar_slots WHERE package_name = ?",
        [package],
        |row| row.get(0),
    )?;
    let set_default = !no_default && slot_count == 0;

    let registry = ToolRegistry::new();
    let arch = tool_arch(package);
    let source_url = if let Some(value) = url {
        value.to_string()
    } else {
        registry
            .get_download_url(package, version, &arch)
            .map_err(convert_tar_error)?
    };
    let checksum_source_url = if let Some(value) = checksum_url {
        Some(value.to_string())
    } else {
        registry
            .get_checksum_url(package, version, &arch)
            .ok()
            .filter(|value| !value.trim().is_empty())
    };

    let mut downloader = TarDownloader::new(Some(app_state.config.rate_limiter.clone()));
    let verifier = TarVerifier::new();
    let temp = tempdir().map_err(IiError::IoError)?;
    let filename = file_name_from_url(&source_url);
    let archive_path = temp.path().join(&filename);

    let checksum_value = if let Some(value) = checksum {
        value.to_string()
    } else if let Some(url_value) = checksum_source_url.as_deref() {
        let content = downloader
            .download_to_string(url_value)
            .await
            .map_err(convert_tar_error)?;
        TarVerifier::parse_checksum_text(&content, &filename).ok_or_else(|| {
            IiError::VerificationFailed(format!(
                "could not parse checksum for '{}' from {}",
                filename, url_value
            ))
        })?
    } else {
        return Err(IiError::VerificationFailed(
            "missing checksum or checksum URL".to_string(),
        ));
    };

    downloader
        .download(&source_url, &archive_path, Some(&checksum_value))
        .await
        .map_err(convert_tar_error)?;
    verifier
        .verify(&archive_path, &checksum_value)
        .map_err(convert_tar_error)?;

    let install_root = default_tar_root();
    let bin_dir = default_tar_bin_dir();
    let installer = TarInstaller::new();
    let install_config = TarInstallConfig {
        package: package.to_string(),
        version: version.to_string(),
        slot: slot_name.clone(),
        source_url: source_url.clone(),
        checksum: Some(checksum_value.clone()),
        checksum_url: checksum_source_url.clone(),
        install_root: install_root.clone(),
        bin_dir: bin_dir.clone(),
        set_default,
    };

    let outcome = installer
        .install(&archive_path, &install_config)
        .map_err(convert_tar_error)?;

    let manifest = TarManifest {
        name: package.to_string(),
        version: version.to_string(),
        source_url: source_url.clone(),
        checksum: checksum_value,
        checksum_type: "sha256".to_string(),
        install_path: outcome.install_dir.to_string_lossy().to_string(),
        slot: slot_name.clone(),
        is_default: set_default,
        binary_symlinks: outcome
            .binary_symlinks
            .iter()
            .map(|path| path.to_string_lossy().to_string())
            .collect(),
    };
    manifest.save(&db)?;

    let manager = SlotManager::new(
        Connection::open(&app_state.config.db_path).map_err(IiError::DatabaseError)?,
    );
    manager
        .create_slot(
            package,
            &slot_name,
            version,
            &outcome.install_dir.to_string_lossy(),
            set_default,
        )
        .map_err(convert_tar_error)?;
    if set_default {
        manager
            .set_default(package, &slot_name)
            .map_err(convert_tar_error)?;
    }
    let slot_info = manager
        .get_slot(package, &slot_name)
        .map_err(convert_tar_error)?
        .ok_or_else(|| IiError::Unknown("failed to load slot after install".to_string()))?;

    let db_for_binaries =
        Connection::open(&app_state.config.db_path).map_err(IiError::DatabaseError)?;
    db_for_binaries.execute("DELETE FROM tar_binaries WHERE slot_id = ?", [slot_info.id])?;
    for symlink_path in &manifest.binary_symlinks {
        let symlink_buf = PathBuf::from(symlink_path);
        let binary_name = symlink_buf
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| IiError::InvalidPath(symlink_buf.clone()))?;
        db_for_binaries.execute(
            "INSERT INTO tar_binaries (slot_id, binary_name, symlink_path) VALUES (?, ?, ?)",
            params![slot_info.id, binary_name, symlink_path],
        )?;
    }

    // Also record in installed_packages so the package is visible to
    // `i list`, `ii update`, `ii remove`, etc.
    let launcher_path_str = manifest
        .binary_symlinks
        .first()
        .map(|s| s.as_str())
        .unwrap_or("");
    let db_for_installed =
        Connection::open(&app_state.config.db_path).map_err(IiError::DatabaseError)?;
    db_for_installed
        .execute(
            "INSERT OR REPLACE INTO installed_packages
            (name, version, repo_name, install_mode, install_date, source, slot, install_dir, launcher_path, desktop_entry_path)
            VALUES (?, ?, '', 'tar', ?, 'tar', ?, ?, ?, NULL)",
            params![
                package,
                version,
                chrono::Utc::now().to_rfc3339(),
                slot_name,
                outcome.install_dir.to_string_lossy().as_ref(),
                launcher_path_str,
            ],
        )
        .map_err(IiError::DatabaseError)?;

    out.success(format!(
        "Installed {} {} in slot '{}' at {}",
        package,
        version,
        slot_name,
        outcome.install_dir.display()
    ));
    Ok(())
}

fn list_tar_packages(app_state: &AppState, package: Option<&str>) -> Result<()> {
    let out = Output::new();
    let db = Connection::open(&app_state.config.db_path).map_err(IiError::DatabaseError)?;
    let manifests = TarManifest::list_installed(&db, package)?;
    if manifests.is_empty() {
        out.print("No tar packages installed.");
        return Ok(());
    }

    out.print("NAME\tVERSION\tSLOT\tPATH\tDEFAULT");
    for manifest in manifests {
        out.print(format!(
            "{}\t{}\t{}\t{}\t{}",
            manifest.name,
            manifest.version,
            manifest.slot,
            manifest.install_path,
            if manifest.is_default { "yes" } else { "no" }
        ));
    }
    Ok(())
}

fn run_tar_package(app_state: &AppState, package: &str, args: &[String]) -> Result<()> {
    let runner = SlotRunner::new(
        Connection::open(&app_state.config.db_path).map_err(IiError::DatabaseError)?,
    );
    let exit_code = runner.run(package, args).map_err(convert_tar_error)?;
    if exit_code != 0 {
        return Err(IiError::CommandFailed(format!(
            "tar package '{}' exited with status {}",
            package, exit_code
        )));
    }
    Ok(())
}

fn set_default_slot(app_state: &AppState, package: &str, slot: &str) -> Result<()> {
    let out = Output::new();
    let manager = SlotManager::new(
        Connection::open(&app_state.config.db_path).map_err(IiError::DatabaseError)?,
    );
    let slot_info = manager
        .get_slot(package, slot)
        .map_err(convert_tar_error)?
        .ok_or_else(|| IiError::PackageNotInstalled(format!("{}@{}", package, slot)))?;
    manager
        .set_default(package, slot)
        .map_err(convert_tar_error)?;

    let install_path = PathBuf::from(slot_info.install_path);
    let install_root = install_path
        .parent()
        .ok_or_else(|| IiError::InvalidPath(install_path.clone()))?
        .to_path_buf();
    let bin_dir = default_tar_bin_dir();
    TarInstaller::set_default_symlinks(package, &install_path, &install_root, &bin_dir)
        .map_err(convert_tar_error)?;

    out.success(format!("Set {} slot '{}' as default", package, slot));
    Ok(())
}

fn cleanup_tar_slots(
    app_state: &AppState,
    package: Option<String>,
    slot: Option<String>,
) -> Result<()> {
    let out = Output::new();
    let cleanup = SlotCleanup::new(
        Connection::open(&app_state.config.db_path).map_err(IiError::DatabaseError)?,
    );
    match (package.as_deref(), slot.as_deref()) {
        (Some(package_name), Some(slot_name)) => {
            cleanup
                .cleanup_slot(package_name, slot_name)
                .map_err(convert_tar_error)?;
            out.success(format!(
                "Cleaned slot '{}' for package '{}'",
                slot_name, package_name
            ));
        }
        _ => {
            let report = cleanup.cleanup_orphans().map_err(convert_tar_error)?;
            out.success(format!(
                "Cleanup complete: removed {} orphaned symlinks",
                report.removed_symlinks
            ));
        }
    }
    Ok(())
}

fn infer_slot_name(version: &str) -> String {
    let version = version.trim_start_matches('v');
    let mut parts = version.split('.');
    let major = parts.next().unwrap_or("default");
    let minor = parts.next().unwrap_or("0");
    format!("{}.{}", major, minor)
}

fn file_name_from_url(url: &str) -> String {
    url.split('/')
        .next_back()
        .map(ToString::to_string)
        .unwrap_or_else(|| "package.tar.gz".to_string())
}

fn default_tar_root() -> PathBuf {
    if crate::security::Security::is_root() {
        PathBuf::from("/usr/local")
    } else {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join(".local/opt/ii-tar")
    }
}

fn default_tar_bin_dir() -> PathBuf {
    if crate::security::Security::is_root() {
        PathBuf::from("/usr/local/bin")
    } else {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join(".local/bin")
    }
}

fn tool_arch(package: &str) -> String {
    match (package, std::env::consts::ARCH) {
        ("go", "x86_64") => "amd64".to_string(),
        ("nodejs", "x86_64") | ("node", "x86_64") => "x64".to_string(),
        (_, "x86_64") => "x86_64".to_string(),
        (_, "aarch64") => "arm64".to_string(),
        (_, value) => value.to_string(),
    }
}

fn convert_tar_error(error: TarInstallError) -> IiError {
    match error {
        TarInstallError::Ii(inner) => inner,
        TarInstallError::Io(inner) => IiError::IoError(inner),
        TarInstallError::Database(inner) => IiError::DatabaseError(inner),
        TarInstallError::Checksum(message)
        | TarInstallError::Install(message)
        | TarInstallError::InvalidMetadata(message) => IiError::PackageOperationFailed(message),
    }
}

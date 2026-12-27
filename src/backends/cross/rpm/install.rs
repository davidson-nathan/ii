//! RPM package installation module
//!
//! This module provides functionality for installing local .rpm files
//! and cross-format installation on different distributions.

use crate::backends::cross::distro;
use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::cli::render::non_native::{phase, OpPhase};
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::infra::download::Downloader;
use crate::infra::progress::Spinner;
use std::path::{Path, PathBuf};

/// Install an .rpm file (local or from URL)
///
/// This function handles both local .rpm files and URLs to .rpm files.
/// It intelligently routes to the appropriate installation method:
///
/// - **On Fedora/RHEL/openSUSE**: Native installation with dnf/zypper
/// - **On Arch Linux**: Cross-format conversion (RPM → PKGBUILD → pacman)
/// - **On Debian/Ubuntu**: Not supported yet (stub)
///
/// # Arguments
/// * `config` - Application configuration
/// * `package_path` - Path to local .rpm file or URL
///
/// # Returns
/// Ok(()) on success, Err on failure
pub async fn install_rpm_file(config: &Config, package_path: &str) -> Result<()> {
    install_rpm_file_with_meta(config, package_path, None, PromptBehavior::default()).await
}

/// Install an .rpm with optional known package metadata from the caller
/// (for example `rpm:mullvad-vpn` from a configured repository).
///
/// Prefer `preferred` fields for UI and PKGBUILD naming when set; fall back to
/// RPM metadata / filename when they are missing.
pub async fn install_rpm_file_with_identity(
    config: &Config,
    package_path: &str,
    preferred_name: Option<&str>,
    preferred_version: Option<&str>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let preferred = match (preferred_name, preferred_version) {
        (None, None) => None,
        (name, ver) => Some(crate::core::models::package_info::PackageInfo {
            name: name.unwrap_or("").to_string(),
            version: ver.unwrap_or("").to_string(),
            filename: String::new(),
            sha256: None,
            verified_key_fingerprint: None,
            url: if package_path.starts_with("http://") || package_path.starts_with("https://") {
                package_path.to_string()
            } else {
                String::new()
            },
            repo_name: String::new(),
            dependencies: Vec::new(),
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        }),
    };
    install_rpm_file_with_meta(config, package_path, preferred.as_ref(), prompt_behavior).await
}

/// Install an .rpm using full optional repo/caller metadata (version, deps, url, checksum).
pub async fn install_rpm_file_with_meta(
    config: &Config,
    package_path: &str,
    preferred: Option<&crate::core::models::package_info::PackageInfo>,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    use crate::backends::cross::foreign_meta::{
        is_placeholder_name, is_placeholder_version, ForeignFormat, ForeignPackageMeta,
    };

    let out = Output::new();
    let spinner_opts = config.spinner_options();

    // Check if this is a URL or local file
    let download_temp =
        if package_path.starts_with("http://") || package_path.starts_with("https://") {
            phase(&out, OpPhase::Downloading, Some("RPM package"));
            let spinner = Spinner::start_with_options("Downloading RPM package...", spinner_opts);

            let temp_dir = tempfile::Builder::new()
                .prefix("ii-rpm-download-")
                .tempdir()
                .map_err(IiError::IoError)?;
            let filename = preferred
                .map(|p| p.filename.as_str())
                .filter(|f| !f.is_empty())
                .map(PathBuf::from)
                .or_else(|| Path::new(package_path).file_name().map(PathBuf::from))
                .ok_or_else(|| IiError::InvalidPackagePath(package_path.to_string()))?;
            let local_path = temp_dir.path().join(
                filename
                    .file_name()
                    .unwrap_or_else(|| std::ffi::OsStr::new("package.rpm")),
            );

            tracing::info!("Downloading .rpm file from: {}", package_path);
            let download_result = {
                let mut downloader = Downloader::new();
                let checksum = config
                    .verification
                    .expected(package_path, preferred.and_then(|p| p.sha256.clone()))?;
                crate::infra::verification::download(
                    &mut downloader,
                    package_path,
                    &local_path,
                    checksum.as_deref(),
                )
                .await
            };
            if let Err(e) = download_result {
                spinner.fail("Download failed");
                return Err(e);
            }
            spinner.clear();
            Some((temp_dir, local_path))
        } else {
            None
        };

    let local_path = download_temp
        .as_ref()
        .map(|(_, path)| path.clone())
        .unwrap_or_else(|| PathBuf::from(package_path));

    // Validate that the file exists
    if !local_path.exists() {
        return Err(IiError::InvalidPackagePath(format!(
            "RPM file not found: {}",
            local_path.display()
        )));
    }

    phase(&out, OpPhase::Verifying, Some("package metadata"));
    let meta = ForeignPackageMeta::resolve(&local_path, preferred, ForeignFormat::Rpm);
    let package_name = preferred
        .map(|p| p.name.as_str())
        .filter(|n| !is_placeholder_name(n))
        .unwrap_or(meta.name.as_str())
        .to_string();
    let package_version = preferred
        .map(|p| p.version.as_str())
        .filter(|v| !is_placeholder_version(v))
        .unwrap_or(meta.version.as_str())
        .to_string();

    out.info(format!(
        "Package: {} {} (RPM)",
        package_name, package_version
    ));

    // Convert / install on the host distro (phases continue inside the backend).
    // No long-lived "Installing..." spinner here: prompts and makepkg need a clean TTY.
    let result = distro::install_with_distro_backend(distro::CrossInstallParams {
        config,
        repo: None,
        package_url: None,
        package_path: Some(&local_path),
        package_name: &package_name,
        package_version: &package_version,
        format: "rpm",
        is_native_format: false,
        prompt_behavior,
        package_meta: preferred.cloned().or_else(|| {
            Some(crate::core::models::package_info::PackageInfo {
                name: package_name.clone(),
                version: package_version.clone(),
                filename: local_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                sha256: meta.sha256.clone(),
                verified_key_fingerprint: None,
                url: meta.source_url.clone().unwrap_or_default(),
                repo_name: preferred.map(|p| p.repo_name.clone()).unwrap_or_default(),
                dependencies: meta.dependencies.clone(),
                install_dir: None,
                launcher_path: None,
                desktop_entry_path: None,
            })
        }),
    });

    // Clean up temp directory if we created one
    if let Some((temp_dir, _)) = download_temp {
        let _ = temp_dir.close();
    }

    if result.is_ok() {
        out.success(format!(
            "Installed {} {} (rpm)",
            package_name, package_version
        ));
    }

    result
}

/// Install an .rpm file on the current distribution
///
/// This is a lower-level function that directly routes to the distribution
/// backend without URL download handling.
///
/// # Arguments
/// * `config` - Application configuration
/// * `package_path` - Path to local .rpm file
///
/// # Returns
/// Ok(()) on success, Err on failure
pub async fn install_rpm_file_native(config: &Config, package_path: &Path) -> Result<()> {
    let package_name = extract_package_name(package_path).unwrap_or_else(|_| "unknown".to_string());

    tracing::info!(
        "Installing RPM package '{}' on current distribution",
        package_name
    );

    distro::install_with_distro_backend(distro::CrossInstallParams {
        config,
        repo: None,
        package_url: None,
        package_path: Some(package_path),
        package_name: &package_name,
        package_version: "1.0",
        format: "rpm",
        is_native_format: false,
        prompt_behavior: PromptBehavior::default(),
        package_meta: None,
    })
}

/// Extract package name from RPM file path/filename.
fn extract_package_name(path: &Path) -> Result<String> {
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| IiError::InvalidPackagePath(path.display().to_string()))?;

    // Common: name-version-release.arch.rpm
    let stem = filename.trim_end_matches(".rpm").trim_end_matches(".RPM");
    let name = stem.split('-').next().unwrap_or(stem);
    Ok(name.to_string())
}

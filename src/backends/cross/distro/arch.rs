//! Arch Linux backend for cross-format package installation
//!
//! This backend provides full support for installing DEB, RPM, and ZST packages
//! on Arch Linux and its derivatives (Manjaro, EndeavourOS).
//!
//! ## Installation Strategy
//!
//! - **DEB → Arch**: Extract DEB contents, generate PKGBUILD, build with makepkg, install with pacman
//! - **RPM → Arch**: Extract RPM contents, generate PKGBUILD, build with makepkg, install with pacman
//! - **ZST → Arch**: Native installation with pacman -U
//!
//! ## Conversion Process
//!
//! 1. Download the foreign package (DEB/RPM)
//! 2. Extract package contents to a temporary directory
//! 3. Generate a PKGBUILD file with appropriate metadata
//! 4. Build the package using makepkg (with proper privilege dropping)
//! 5. Install the resulting .pkg.tar.zst with pacman -U
//!
//! ## Advantages Over debtap
//!
//! - No external dependencies (debtap is not required)
//! - Full control over the conversion process
//! - Proper privilege handling (drops to non-root for building)
//! - Consistent with the repository installation flow

use super::CrossDistroBackend;
use crate::app::common::updater::UpdateInfo;
use crate::backends::cross::manager::PackageInfo;
use crate::config::{Config, RepoConfig};
use crate::core::errors::{IiError, Result};
use crate::core::repository_service::RepositoryService;
use crate::infra::command::run_command_with_status;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};

/// Arch Linux backend implementation
///
/// This backend handles installation of DEB, RPM, and ZST packages on Arch Linux.
pub struct ArchBackend;

/// Stub backend for Debian/Ubuntu (not supported yet)
pub struct DebianStub;

/// Stub backend for Fedora/RHEL (not supported yet)
pub struct FedoraStub;

/// Stub backend for openSUSE (not supported yet)
pub struct OpenSUSEStub;

impl CrossDistroBackend for ArchBackend {
    fn distro_label(&self) -> &'static str {
        "Arch Linux"
    }

    fn supports_current_distro(&self) -> bool {
        true
    }

    fn install_native(&self, _config: &Config, package_path: &Path) -> Result<()> {
        tracing::info!("Installing native Arch package: {:?}", package_path);

        run_command_with_status(
            Command::new("sudo")
                .args(["pacman", "-U", "--noconfirm"])
                .arg(package_path),
            "pacman -U",
        )
    }

    fn install_cross_repo(
        &self,
        config: &Config,
        repo: &RepoConfig,
        package_url: &str,
        package_name: &str,
        package_version: &str,
    ) -> Result<()> {
        tracing::info!(
            "Installing {} from repository on Arch (cross-format)",
            package_name
        );

        let build_dir = config
            .build_root
            .join(format!("ii-cross-{}", package_name));
        std::fs::create_dir_all(&build_dir)?;

        let package_info = PackageInfo {
            name: package_name.to_string(),
            version: package_version.to_string(),
            filename: package_url.split('/').last().unwrap_or("package").to_string(),
            sha256: None,
            url: package_url.to_string(),
            repo_name: repo.name.clone(),
            dependencies: Vec::new(),
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        };

        let update_info = UpdateInfo {
            name: package_name.to_string(),
            current_version: package_version.to_string(),
            latest_version: package_version.to_string(),
            repo_name: repo.name.clone(),
            repo_type: match &repo.repo_type {
                crate::config::RepoType::Deb { .. } => "deb",
                crate::config::RepoType::Rpm { .. } => "rpm",
                crate::config::RepoType::Tarball { .. } => "tarball",
            }
            .to_string(),
            package_info: package_info.clone(),
        };

        // Create RepositoryService for generate_pkgbuild_for_cross
        let db_conn = rusqlite::Connection::open(&config.db_path)
            .map_err(IiError::DatabaseError)?;
        let repository_service = RepositoryService::new(Arc::new(Mutex::new(db_conn)));

        let pkgbuild_content = crate::app::cross::generate_pkgbuild_for_cross(
            &package_info,
            &build_dir,
        )?;
        std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

        let existing_pkg = std::fs::read_dir(&build_dir)?
            .filter_map(|r| r.ok())
            .find(|entry| {
                let path = entry.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                name.ends_with(".pkg.tar") || name.ends_with(".pkg.tar.zst")
            });

        let built_pkg = if let Some(entry) = existing_pkg {
            println!("Using existing built package: {}", entry.path().display());
            entry.path()
        } else {
            println!("Building package...");
            crate::builder::MakepkgBuilder::build(&build_dir.join("PKGBUILD"), true)?
        };

        println!("Package ready: {}", built_pkg.display());

        let built_pkg_str = built_pkg
            .to_str()
            .ok_or_else(|| IiError::InvalidPath(built_pkg.clone()))?;
        run_command_with_status(
            Command::new("sudo").args(["pacman", "-U", "--noconfirm", built_pkg_str]),
            "pacman -U",
        )
    }

    fn install_cross_deb(&self, config: &Config, package_path: &Path) -> Result<()> {
        tracing::info!("Installing DEB package on Arch (cross-format)");

        let package_name = extract_package_name_from_deb(package_path)?;

        let build_dir = config
            .build_root
            .join(format!("ii-cross-deb-{}", package_name));
        std::fs::create_dir_all(&build_dir)?;

        // Copy the file to build directory
        let filename = package_path.file_name().unwrap_or("package.deb".as_ref());
        let local_deb_path = build_dir.join(filename);
        std::fs::copy(package_path, &local_deb_path)?;

        let package_info = PackageInfo {
            name: package_name.clone(),
            version: "1.0".to_string(),
            filename: local_deb_path.file_name().unwrap().to_string_lossy().to_string(),
            sha256: None,
            url: local_deb_path.to_string_lossy().to_string(),
            repo_name: "local-deb".to_string(),
            dependencies: Vec::new(),
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        };

        let update_info = UpdateInfo {
            name: package_name.clone(),
            current_version: "1.0".to_string(),
            latest_version: "1.0".to_string(),
            repo_name: "local-deb".to_string(),
            repo_type: "deb".to_string(),
            package_info: package_info.clone(),
        };

        let db_conn = rusqlite::Connection::open(&config.db_path).map_err(IiError::DatabaseError)?;
        let repository_service = RepositoryService::new(Arc::new(Mutex::new(db_conn)));

        let pkgbuild_content = crate::app::cross::generate_pkgbuild_for_cross(
            &package_info,
            &build_dir,
        )?;
        std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

        // Copy DEB file to build directory for makepkg
        let deb_filename = local_deb_path.file_name().unwrap().to_string_lossy().to_string();
        let pkgbuild_dir = build_dir.join("src");
        std::fs::create_dir_all(&pkgbuild_dir)?;
        std::fs::copy(&local_deb_path, pkgbuild_dir.join(&deb_filename))?;

        println!("Building package from DEB...");
        let built_pkg = crate::builder::MakepkgBuilder::build(&build_dir.join("PKGBUILD"), true)?;

        println!("Package ready: {}", built_pkg.display());

        let built_pkg_str = built_pkg
            .to_str()
            .ok_or_else(|| IiError::InvalidPath(built_pkg.clone()))?;
        run_command_with_status(
            Command::new("sudo").args(["pacman", "-U", "--noconfirm", built_pkg_str]),
            "pacman -U",
        )
    }

    fn install_cross_rpm(&self, config: &Config, package_path: &Path) -> Result<()> {
        tracing::info!("Installing RPM package on Arch (cross-format)");

        let package_name = extract_package_name_from_rpm(package_path)?;

        let build_dir = config
            .build_root
            .join(format!("ii-cross-rpm-{}", package_name));
        std::fs::create_dir_all(&build_dir)?;

        // Copy the file to build directory
        let filename = package_path.file_name().unwrap_or("package.rpm".as_ref());
        let local_rpm_path = build_dir.join(filename);
        std::fs::copy(package_path, &local_rpm_path)?;

        let package_info = PackageInfo {
            name: package_name.clone(),
            version: "1.0".to_string(),
            filename: local_rpm_path.file_name().unwrap().to_string_lossy().to_string(),
            sha256: None,
            url: local_rpm_path.to_string_lossy().to_string(),
            repo_name: "local-rpm".to_string(),
            dependencies: Vec::new(),
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        };

        let update_info = UpdateInfo {
            name: package_name.clone(),
            current_version: "1.0".to_string(),
            latest_version: "1.0".to_string(),
            repo_name: "local-rpm".to_string(),
            repo_type: "rpm".to_string(),
            package_info: package_info.clone(),
        };

        let db_conn = rusqlite::Connection::open(&config.db_path).map_err(IiError::DatabaseError)?;
        let repository_service = RepositoryService::new(Arc::new(Mutex::new(db_conn)));

        let pkgbuild_content = crate::app::cross::generate_pkgbuild_for_cross(
            &package_info,
            &build_dir,
        )?;
        std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;
        let rpm_filename = local_rpm_path.file_name().unwrap().to_string_lossy().to_string();
        let pkgbuild_dir = build_dir.join("src");
        std::fs::create_dir_all(&pkgbuild_dir)?;
        std::fs::copy(&local_rpm_path, pkgbuild_dir.join(&rpm_filename))?;

        println!("Building package from RPM...");
        let built_pkg = crate::builder::MakepkgBuilder::build(&build_dir.join("PKGBUILD"), true)?;

        println!("Package ready: {}", built_pkg.display());

        let built_pkg_str = built_pkg
            .to_str()
            .ok_or_else(|| IiError::InvalidPath(built_pkg.clone()))?;
        run_command_with_status(
            Command::new("sudo").args(["pacman", "-U", "--noconfirm", built_pkg_str]),
            "pacman -U",
        )
    }

    fn install_cross_zst(&self, _config: &Config, package_path: &Path) -> Result<()> {
        tracing::info!("Installing ZST package on Arch (native format)");

        run_command_with_status(
            Command::new("sudo")
                .args(["pacman", "-U", "--noconfirm"])
                .arg(package_path),
            "pacman -U",
        )
    }
}

/// Stub implementation for Debian/Ubuntu
impl CrossDistroBackend for DebianStub {
    fn distro_label(&self) -> &'static str {
        "Debian/Ubuntu"
    }

    fn supports_current_distro(&self) -> bool {
        false
    }

    fn install_native(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native DEB packages with apt/dpkg.".to_string()
        ))
    }

    fn install_cross_repo(
        &self,
        _config: &Config,
        _repo: &RepoConfig,
        _package_url: &str,
        _package_name: &str,
        _package_version: &str,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native DEB packages with apt/dpkg.".to_string()
        ))
    }

    fn install_cross_deb(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             DEB packages should be installed directly with apt/dpkg.".to_string()
        ))
    }

    fn install_cross_rpm(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             This feature is planned for future releases.".to_string()
        ))
    }

    fn install_cross_zst(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             This feature is planned for future releases.".to_string()
        ))
    }
}

/// Stub implementation for Fedora/RHEL
impl CrossDistroBackend for FedoraStub {
    fn distro_label(&self) -> &'static str {
        "Fedora/RHEL"
    }

    fn supports_current_distro(&self) -> bool {
        false
    }

    fn install_native(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native RPM packages with dnf/yum.".to_string()
        ))
    }

    fn install_cross_repo(
        &self,
        _config: &Config,
        _repo: &RepoConfig,
        _package_url: &str,
        _package_name: &str,
        _package_version: &str,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native RPM packages with dnf/yum.".to_string()
        ))
    }

    fn install_cross_deb(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             This feature is planned for future releases.".to_string()
        ))
    }

    fn install_cross_rpm(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             RPM packages should be installed directly with dnf/yum.".to_string()
        ))
    }

    fn install_cross_zst(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             This feature is planned for future releases.".to_string()
        ))
    }
}

/// Stub implementation for openSUSE
impl CrossDistroBackend for OpenSUSEStub {
    fn distro_label(&self) -> &'static str {
        "openSUSE"
    }

    fn supports_current_distro(&self) -> bool {
        false
    }

    fn install_native(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native RPM packages with zypper.".to_string()
        ))
    }

    fn install_cross_repo(
        &self,
        _config: &Config,
        _repo: &RepoConfig,
        _package_url: &str,
        _package_name: &str,
        _package_version: &str,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             This feature is planned for future releases.".to_string()
        ))
    }

    fn install_cross_deb(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             This feature is planned for future releases.".to_string()
        ))
    }

    fn install_cross_rpm(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             RPM packages should be installed directly with zypper.".to_string()
        ))
    }

    fn install_cross_zst(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             This feature is planned for future releases.".to_string()
        ))
    }
}

//// Extract package name from a DEB file
fn extract_package_name_from_deb(deb_path: &Path) -> Result<String> {
    let temp_dir = tempfile::Builder::new()
        .prefix("ii-deb-extract-")
        .tempdir()
        .map_err(|e| IiError::IoError(e))?;

    // List contents to find control archive
    let output = Command::new("ar")
        .arg("t")
        .arg(deb_path)
        .output()
        .map_err(|e| IiError::CommandFailed(format!("ar command failed: {}", e)))?;

    if !output.status.success() {
        return Err(IiError::CommandFailed(
            "Failed to list .deb contents".to_string()
        ));
    }

    let contents = String::from_utf8_lossy(&output.stdout);
    let control_file = contents
        .lines()
        .find(|line| line.starts_with("control.tar."))
        .ok_or_else(|| IiError::InvalidDebFile("No control.tar found".to_string()))?;

    // Extract control archive
    let control_archive = temp_dir.path().join("control");
    let _ = Command::new("ar")
        .arg("x")
        .arg(deb_path)
        .arg(control_file)
        .current_dir(temp_dir.path())
        .output();

    // Extract to get control file
    let extract_dir = temp_dir.path().join("extract");
    std::fs::create_dir_all(&extract_dir)
        .map_err(|e| IiError::IoError(e))?;
    let _ = Command::new("tar")
        .arg("xf")
        .arg(&control_archive)
        .current_dir(&extract_dir)
        .output();

    // Read control file and parse package name
    let control_path = extract_dir.join("./control");
    let content = std::fs::read_to_string(&control_path)
        .map_err(|e| IiError::IoError(e))?;

    for line in content.lines() {
        if let Some(name) = line.strip_prefix("Package: ") {
            return Ok(name.trim().to_string());
        }
    }

    Err(IiError::InvalidDebFile("No Package field in control file".to_string()))
}

/// Extract package name from an RPM file
fn extract_package_name_from_rpm(rpm_path: &Path) -> Result<String> {
    let output = Command::new("rpm")
        .arg("-qp")
        .arg("--queryformat")
        .arg("%{NAME}")
        .arg(rpm_path)
        .output()
        .map_err(|e| IiError::CommandFailed(format!("rpm command failed: {}", e)))?;

    if output.status.success() {
        let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !name.is_empty() {
            return Ok(name);
        }
    }

    Err(IiError::CommandFailed(
        "Failed to extract package name from RPM".to_string()
    ))
}

/// Download a file from URL to local path
fn download_file(url: &str, dest: &Path) -> Result<()> {
    tracing::info!("Downloading from {} to {:?}", url, dest);

    // Use blocking runtime for download
    let runtime = tokio::runtime::Handle::try_current()
        .map_err(|e| IiError::Unknown(format!("No tokio runtime available: {}", e)))?;

    let content = runtime.block_on(async {
        let response = reqwest::get(url).await.map_err(|e| {
            IiError::Unknown(format!("Failed to download: {}", e))
        })?;

        if !response.status().is_success() {
            return Err(IiError::Unknown(format!(
                "HTTP error: {}",
                response.status()
            )));
        }

        response.bytes().await.map_err(|e| {
            IiError::Unknown(format!("Failed to read response: {}", e))
        })
    })?;

    let content_len = content.len();
    std::fs::write(dest, &content)
        .map_err(|e| IiError::IoError(e))?;

    tracing::info!("Downloaded {} bytes", content_len);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arch_backend_label() {
        let backend = ArchBackend;
        assert_eq!(backend.distro_label(), "Arch Linux");
        assert!(backend.supports_current_distro());
    }

    #[test]
    fn test_stub_backends() {
        let debian = DebianStub;
        let fedora = FedoraStub;
        let suse = OpenSUSEStub;

        assert_eq!(debian.distro_label(), "Debian/Ubuntu");
        assert_eq!(fedora.distro_label(), "Fedora/RHEL");
        assert_eq!(suse.distro_label(), "openSUSE");

        assert!(!debian.supports_current_distro());
        assert!(!fedora.supports_current_distro());
        assert!(!suse.supports_current_distro());
    }
}

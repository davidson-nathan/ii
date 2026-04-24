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
use crate::config::{Config, RepoConfig};
use crate::core::errors::{IiError, Result};
use crate::core::models::package_info::PackageInfo;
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

        let build_dir = config.build_root.join(format!("ii-cross-{}", package_name));
        std::fs::create_dir_all(&build_dir)?;

        let package_info = PackageInfo {
            name: package_name.to_string(),
            version: package_version.to_string(),
            filename: package_url
                .split('/')
                .next_back()
                .unwrap_or("package")
                .to_string(),
            sha256: None,
            url: package_url.to_string(),
            repo_name: repo.name.clone(),
            dependencies: Vec::new(),
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        };

        let _update_info = UpdateInfo {
            name: package_name.to_string(),
            current_version: package_version.to_string(),
            latest_version: package_version.to_string(),
            repo_name: repo.name.clone(),
            repo_type: match &repo.repo_type {
                crate::config::RepoType::Deb { .. } => "deb",
                crate::config::RepoType::Rpm { .. } => "rpm",
                crate::config::RepoType::Tarball { .. } => "tarball",
                crate::config::RepoType::Zst { .. } => "zst",
            }
            .to_string(),
            package_info: package_info.clone(),
        };

        // Create RepositoryService for generate_pkgbuild_for_cross
        let db_conn =
            rusqlite::Connection::open(&config.db_path).map_err(IiError::DatabaseError)?;
        let _repository_service = RepositoryService::new(Arc::new(Mutex::new(db_conn)));

        let pkgbuild_content =
            crate::app::cross::generate_pkgbuild_for_cross(&package_info, &build_dir)?;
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
            filename: local_deb_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string(),
            sha256: None,
            url: local_deb_path.to_string_lossy().to_string(),
            repo_name: "local-deb".to_string(),
            dependencies: Vec::new(),
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        };

        let _update_info = UpdateInfo {
            name: package_name.clone(),
            current_version: "1.0".to_string(),
            latest_version: "1.0".to_string(),
            repo_name: "local-deb".to_string(),
            repo_type: "deb".to_string(),
            package_info: package_info.clone(),
        };

        let db_conn =
            rusqlite::Connection::open(&config.db_path).map_err(IiError::DatabaseError)?;
        let _repository_service = RepositoryService::new(Arc::new(Mutex::new(db_conn)));

        let pkgbuild_content =
            crate::app::cross::generate_pkgbuild_for_cross(&package_info, &build_dir)?;
        std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

        // Copy DEB file to build directory for makepkg
        let deb_filename = local_deb_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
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
            filename: local_rpm_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .to_string(),
            sha256: None,
            url: local_rpm_path.to_string_lossy().to_string(),
            repo_name: "local-rpm".to_string(),
            dependencies: Vec::new(),
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        };

        let _update_info = UpdateInfo {
            name: package_name.clone(),
            current_version: "1.0".to_string(),
            latest_version: "1.0".to_string(),
            repo_name: "local-rpm".to_string(),
            repo_type: "rpm".to_string(),
            package_info: package_info.clone(),
        };

        let db_conn =
            rusqlite::Connection::open(&config.db_path).map_err(IiError::DatabaseError)?;
        let _repository_service = RepositoryService::new(Arc::new(Mutex::new(db_conn)));

        let pkgbuild_content =
            crate::app::cross::generate_pkgbuild_for_cross(&package_info, &build_dir)?;
        std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;
        let rpm_filename = local_rpm_path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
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
///
/// ⚠️  TODO: Implement Debian/Ubuntu backend
///
/// This stub allows the code to compile and detection to work, but cross-format
/// installation is not yet implemented for Debian-based distributions.
///
/// WHEN IMPLEMENTING:
/// 1. Rename `DebianStub` → `DebianBackend`
/// 2. Change `supports_current_distro()` to return `true`
/// 3. Implement the following methods:
///    - install_native(): Install .deb files with apt/dkg
///    - install_cross_deb(): Natively install DEB (no conversion needed)
///    - install_cross_rpm(): Convert RPM → DEB using alien (or similar)
///    - install_cross_zst(): Extract Arch package, manual install to /opt
///    - install_cross_repo(): Handle repository-based installations
/// 4. Update test_backend_detection() in distro.rs to mark Debian as fully supported
/// 5. Test on actual Debian/Ubuntu systems
///
/// REFERENCE: See `ArchBackend` above for a full implementation example.
///
/// Debian/Ubuntu packages to consider:
/// - alien: Converts between package formats (rpm→deb, etc.)
/// - dpkg: Low-level package manager
/// - apt: High-level package manager
impl CrossDistroBackend for DebianStub {
    fn distro_label(&self) -> &'static str {
        "Debian/Ubuntu"
    }

    fn supports_current_distro(&self) -> bool {
        // TODO: Change to `true` when implementing Debian backend
        false
    }

    fn install_native(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native DEB packages with apt/dpkg."
                .to_string(),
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
             For now, please use native DEB packages with apt/dpkg."
                .to_string(),
        ))
    }

    fn install_cross_deb(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             DEB packages should be installed directly with apt/dpkg."
                .to_string(),
        ))
    }

    fn install_cross_rpm(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }

    fn install_cross_zst(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }
}

/// Stub implementation for Fedora/RHEL
///
/// ⚠️  TODO: Implement Fedora/RHEL backend
///
/// This stub allows the code to compile and detection to work, but cross-format
/// installation is not yet implemented for Red Hat-based distributions.
///
/// WHEN IMPLEMENTING:
/// 1. Rename `FedoraStub` → `FedoraBackend`
/// 2. Change `supports_current_distro()` to return `true`
/// 3. Implement the following methods:
///    - install_native(): Install .rpm files with dnf/yum
///    - install_cross_rpm(): Natively install RPM (no conversion needed)
///    - install_cross_deb(): Convert DEB → RPM using alien (or similar)
///    - install_cross_zst(): Extract Arch package, manual install to /opt
///    - install_cross_repo(): Handle repository-based installations
/// 4. Update test_backend_detection() in distro.rs to mark Fedora as fully supported
/// 5. Test on actual Fedora/RHEL/CentOS/Alma/Rocky systems
///
/// REFERENCE: See `ArchBackend` above for a full implementation example.
///
/// Fedora/RHEL packages to consider:
/// - alien: Converts between package formats (deb→rpm, etc.)
/// - rpm: Low-level package manager
/// - dnf/yum: High-level package manager
impl CrossDistroBackend for FedoraStub {
    fn distro_label(&self) -> &'static str {
        "Fedora/RHEL"
    }

    fn supports_current_distro(&self) -> bool {
        // TODO: Change to `true` when implementing Fedora backend
        false
    }

    fn install_native(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native RPM packages with dnf/yum."
                .to_string(),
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
             For now, please use native RPM packages with dnf/yum."
                .to_string(),
        ))
    }

    fn install_cross_deb(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }

    fn install_cross_rpm(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             RPM packages should be installed directly with dnf/yum."
                .to_string(),
        ))
    }

    fn install_cross_zst(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }
}

/// Stub implementation for openSUSE
///
/// ⚠️  TODO: Implement openSUSE backend
///
/// This stub allows the code to compile and detection to work, but cross-format
/// installation is not yet implemented for openSUSE.
///
/// WHEN IMPLEMENTING:
/// 1. Rename `OpenSUSEStub` → `OpenSUSEBackend`
/// 2. Change `supports_current_distro()` to return `true`
/// 3. Implement the following methods:
///    - install_native(): Install .rpm files with zypper
///    - install_cross_rpm(): Natively install RPM (no conversion needed)
///    - install_cross_deb(): Convert DEB → RPM using alien (or similar)
///    - install_cross_zst(): Extract Arch package, manual install to /opt
///    - install_cross_repo(): Handle repository-based installations
/// 4. Update test_backend_detection() in distro.rs to mark openSUSE as fully supported
/// 5. Test on actual openSUSE systems (Tumbleweed/Leap)
///
/// REFERENCE: See `ArchBackend` above for a full implementation example.
///
/// openSUSE packages to consider:
/// - alien: Converts between package formats (deb→rpm, etc.)
/// - rpm: Low-level package manager
/// - zypper: High-level package manager
impl CrossDistroBackend for OpenSUSEStub {
    fn distro_label(&self) -> &'static str {
        "openSUSE"
    }

    fn supports_current_distro(&self) -> bool {
        // TODO: Change to `true` when implementing openSUSE backend
        false
    }

    fn install_native(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native RPM packages with zypper."
                .to_string(),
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
             This feature is planned for future releases."
                .to_string(),
        ))
    }

    fn install_cross_deb(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }

    fn install_cross_rpm(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             RPM packages should be installed directly with zypper."
                .to_string(),
        ))
    }

    fn install_cross_zst(&self, _config: &Config, _package_path: &Path) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }
}

/// Extract package name from a DEB file
fn extract_package_name_from_deb(deb_path: &Path) -> Result<String> {
    let temp_dir = tempfile::Builder::new()
        .prefix("ii-deb-extract-")
        .tempdir()
        .map_err(IiError::IoError)?;

    // List contents to find control archive
    let output = Command::new("ar")
        .arg("t")
        .arg(deb_path)
        .output()
        .map_err(|e| IiError::CommandFailed(format!("ar command failed: {}", e)))?;

    if !output.status.success() {
        return Err(IiError::CommandFailed(
            "Failed to list .deb contents".to_string(),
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
    std::fs::create_dir_all(&extract_dir).map_err(IiError::IoError)?;
    let _ = Command::new("tar")
        .arg("xf")
        .arg(&control_archive)
        .current_dir(&extract_dir)
        .output();

    // Read control file and parse package name
    let control_path = extract_dir.join("./control");
    let content = std::fs::read_to_string(&control_path).map_err(IiError::IoError)?;

    for line in content.lines() {
        if let Some(name) = line.strip_prefix("Package: ") {
            return Ok(name.trim().to_string());
        }
    }

    Err(IiError::InvalidDebFile(
        "No Package field in control file".to_string(),
    ))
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
        "Failed to extract package name from RPM".to_string(),
    ))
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

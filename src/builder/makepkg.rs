use std::os::unix::process::CommandExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use crate::core::errors::{IiError, Result};

/// Makepkg wrapper for building Arch Linux packages
#[derive(Debug, Clone)]
pub struct MakepkgBuilder;

impl MakepkgBuilder {
    /// Build a package using makepkg (sandboxed)
    pub fn build(pkgbuild_path: &Path, noconfirm: bool) -> Result<PathBuf> {
        Self::build_internal(pkgbuild_path, noconfirm, true, false)
    }

    /// Build a package using makepkg (sandboxed), optionally forcing overwrite of an
    /// existing package artifact (`makepkg -f`).
    pub fn build_force(pkgbuild_path: &Path, noconfirm: bool, force: bool) -> Result<PathBuf> {
        Self::build_internal(pkgbuild_path, noconfirm, true, force)
    }

    /// Build a package using makepkg without sandboxing
    pub fn build_unsandboxed(pkgbuild_path: &Path, noconfirm: bool) -> Result<PathBuf> {
        Self::build_internal(pkgbuild_path, noconfirm, false, false)
    }

    fn build_internal(
        pkgbuild_path: &Path,
        noconfirm: bool,
        use_sandbox: bool,
        force: bool,
    ) -> Result<PathBuf> {
        tracing::info!(
            "Building package from: {} (force={})",
            pkgbuild_path.display(),
            force
        );

        let build_dir = pkgbuild_path.parent().ok_or_else(|| {
            IiError::MakepkgFailed("PKGBUILD path has no parent directory".to_string())
        })?;

        let is_root = crate::security::Security::is_root();

        let status = if use_sandbox {
            // Sandbox path (existing logic)
            let mut sandbox = crate::sandbox::Sandbox::new("makepkg");

            if is_root {
                let sudo_user = crate::security::Security::get_sudo_user()
                    .ok_or_else(|| IiError::PrivilegeError("Running as root without sudo context (SUDO_USER). Cannot drop privileges safely.".to_string()))?;

                tracing::info!(
                    "Running as root, dropping privileges to user '{}' for build (sandboxed)",
                    sudo_user
                );

                crate::security::Security::fix_dir_ownership(build_dir, &sudo_user)?;

                let (uid, gid) = crate::security::Security::get_user_ids(&sudo_user)?;
                sandbox = sandbox.uid(uid).gid(gid);
            }

            if noconfirm {
                sandbox = sandbox.arg("--noconfirm");
            }
            if force {
                sandbox = sandbox.arg("-f");
            }

            sandbox = sandbox.current_dir(build_dir);

            let mut cmd = sandbox.into_command();
            cmd.status()
                .map_err(|e: std::io::Error| IiError::MakepkgFailed(e.to_string()))?
        } else {
            // Direct execution path (no sandbox)
            let mut cmd = Command::new("makepkg");

            if noconfirm {
                cmd.arg("--noconfirm");
            }
            if force {
                cmd.arg("-f");
            }

            cmd.current_dir(build_dir);

            if is_root {
                if let Some(sudo_user) = crate::security::Security::get_sudo_user() {
                    crate::security::Security::fix_dir_ownership(build_dir, &sudo_user)?;
                    let (uid, gid) = crate::security::Security::get_user_ids(&sudo_user)?;
                    cmd.uid(uid).gid(gid);
                }
            }

            cmd.status()
                .map_err(|e: std::io::Error| IiError::MakepkgFailed(e.to_string()))?
        };

        if !status.success() {
            return Err(IiError::MakepkgFailed(
                "Build failed (check output above)".to_string(),
            ));
        }

        let pkg_path = Self::find_built_package(build_dir)?;

        tracing::info!("Package built: {}", pkg_path.display());

        Ok(pkg_path)
    }

    /// Find an already-built package artifact in a build directory, if any.
    pub fn find_existing_package(dir: &Path) -> Option<PathBuf> {
        Self::find_built_package(dir).ok()
    }

    /// Build and install a package using makepkg
    pub fn build_and_install(pkgbuild_path: &Path, noconfirm: bool) -> Result<()> {
        let pkg_path = Self::build(pkgbuild_path, noconfirm)?;

        Self::install(&pkg_path, noconfirm)?;

        Ok(())
    }

    /// Install a .pkg.tar.zst package
    pub fn install(package_path: &Path, noconfirm: bool) -> Result<()> {
        tracing::info!("Installing package: {}", package_path.display());

        let mut cmd = Command::new("pacman");

        if noconfirm {
            cmd.arg("--noconfirm");
            cmd.arg("-U");
        }

        cmd.arg(package_path);

        let output = cmd
            .output()
            .map_err(|e| IiError::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(IiError::CommandFailed(stderr.to_string()));
        }

        tracing::info!("Package installed successfully");

        Ok(())
    }

    /// Find the built package file in the directory
    fn find_built_package(dir: &Path) -> Result<PathBuf> {
        // Suffix priority matches the previous glob pattern order.
        let suffixes = [
            ".pkg.tar.zst",
            ".pkg.tar.gz",
            ".pkg.tar.xz",
            ".pkg.tar.bz2",
            ".pkg.tar",
        ];

        if let Some(path) = crate::infra::file_match::first_file_with_suffixes(dir, &suffixes)? {
            return Ok(path);
        }

        Err(IiError::MakepkgFailed("No built package found".to_string()))
    }

    /// Check if makepkg is available
    pub fn is_available() -> bool {
        Command::new("which")
            .arg("makepkg")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Get makepkg version
    pub fn version() -> Result<String> {
        let output = Command::new("makepkg")
            .arg("--version")
            .output()
            .map_err(|e| IiError::MakepkgFailed(e.to_string()))?;

        if output.status.success() {
            let version = String::from_utf8_lossy(&output.stdout);
            Ok(version.trim().to_string())
        } else {
            Err(IiError::MakepkgFailed(
                "Failed to get makepkg version".to_string(),
            ))
        }
    }
}

/// Check if running on Arch Linux
pub fn is_arch_linux() -> bool {
    let os_release = std::fs::read_to_string("/etc/os-release")
        .ok()
        .unwrap_or_default();

    os_release.contains("Arch") || os_release.contains("Manjaro")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_makepkg_availability() {
        // This test will only pass on systems with makepkg
        if MakepkgBuilder::is_available() {
            let version = MakepkgBuilder::version();
            assert!(version.is_ok());
        }
    }
}

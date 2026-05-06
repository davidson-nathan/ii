//! Native Package Tracking Module
//!
//! This module provides functionality for tracking native packages (apt, dnf, pacman, etc.)
//! in the database. Native packages are tracked read-only for search, history, and
//! conflict detection purposes.

use crate::backends::native::detect::Distro;
use crate::backends::native::PackageManagerExecutor;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::source::PackageSource;
use rusqlite::Connection;
use std::time::SystemTime;

/// Native package tracker for tracking system packages
pub struct NativeTracker {
    db: Connection,
}

impl NativeTracker {
    /// Create a new native tracker
    pub fn new(db: Connection) -> Self {
        Self { db }
    }

    /// Query native package manager for installed packages
    pub fn query_native_packages(&self, config: &Config) -> Result<Vec<NativePackage>> {
        let distro = Distro::detect()?;

        // Create a temporary package manager executor
        let mut pm = PackageManagerExecutor::new(config)?
            .with_animation(config.loading_animation())
            .with_silent();

        // Get list of installed packages from native package manager
        // This is a simplified implementation - in production, you'd want to
        // get actual version information
        let packages = match distro {
            Distro::Debian | Distro::Ubuntu | Distro::DebianDerived => {
                // Use dpkg to get installed packages
                self.query_dpkg_packages()?
            }
            Distro::Arch | Distro::Manjaro | Distro::EndeavourOS => {
                // Use pacman to get installed packages
                self.query_pacman_packages()?
            }
            Distro::Fedora | Distro::CentOS | Distro::RHEL => {
                // Use rpm to get installed packages
                self.query_rpm_packages()?
            }
            Distro::OpenSuse => {
                // Use zypper to get installed packages
                self.query_zypper_packages()?
            }
            Distro::Alpine => {
                // Use apk to get installed packages
                self.query_apk_packages()?
            }
            Distro::Unknown => {
                tracing::warn!("Unknown distribution, cannot query native packages");
                Vec::new()
            }
        };

        Ok(packages)
    }

    /// Query installed packages using dpkg (Debian/Ubuntu)
    fn query_dpkg_packages(&self) -> Result<Vec<NativePackage>> {
        let output = std::process::Command::new("dpkg")
            .args(["-l"])
            .output()
            .map_err(|e| IiError::IoError(e))?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut packages = Vec::new();

        for line in stdout.lines().skip(5) {
            // dpkg -l output format: ii  packagename  version  description
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 && parts[0] == "ii" {
                packages.push(NativePackage {
                    name: parts[1].to_string(),
                    version: parts[2].to_string(),
                    source: PackageSource::Native,
                });
            }
        }

        Ok(packages)
    }

    /// Query installed packages using pacman (Arch Linux)
    fn query_pacman_packages(&self) -> Result<Vec<NativePackage>> {
        let output = std::process::Command::new("pacman")
            .args(["-Q"])
            .output()
            .map_err(|e| IiError::IoError(e))?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut packages = Vec::new();

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                packages.push(NativePackage {
                    name: parts[0].to_string(),
                    version: parts[1].to_string(),
                    source: PackageSource::Native,
                });
            }
        }

        Ok(packages)
    }

    /// Query installed packages using rpm (Fedora/RHEL)
    fn query_rpm_packages(&self) -> Result<Vec<NativePackage>> {
        let output = std::process::Command::new("rpm")
            .args(["-qa", "--queryformat", "%{NAME} %{VERSION}\\n"])
            .output()
            .map_err(|e| IiError::IoError(e))?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut packages = Vec::new();

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                packages.push(NativePackage {
                    name: parts[0].to_string(),
                    version: parts[1].to_string(),
                    source: PackageSource::Native,
                });
            }
        }

        Ok(packages)
    }

    /// Query installed packages using zypper (OpenSUSE)
    fn query_zypper_packages(&self) -> Result<Vec<NativePackage>> {
        let output = std::process::Command::new("zypper")
            .args(["packages", "--installed-only", "-t", "package"])
            .output()
            .map_err(|e| IiError::IoError(e))?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut packages = Vec::new();

        for line in stdout.lines().skip(4) {
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() >= 2 {
                let name = parts[1].trim().to_string();
                let version = parts[2].trim().to_string();
                packages.push(NativePackage {
                    name,
                    version,
                    source: PackageSource::Native,
                });
            }
        }

        Ok(packages)
    }

    /// Query installed packages using apk (Alpine)
    fn query_apk_packages(&self) -> Result<Vec<NativePackage>> {
        let output = std::process::Command::new("apk")
            .args(["list", "--installed"])
            .output()
            .map_err(|e| IiError::IoError(e))?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut packages = Vec::new();

        for line in stdout.lines() {
            // Format: packageName-version-rX
            let parts: Vec<&str> = line.split('-').collect();
            if !parts.is_empty() {
                let name = parts[0].to_string();
                // Version is everything after the first dash until the next dash
                let version = if parts.len() >= 2 {
                    parts[1..parts.len() - 1].join("-")
                } else {
                    String::new()
                };
                packages.push(NativePackage {
                    name,
                    version,
                    source: PackageSource::Native,
                });
            }
        }

        Ok(packages)
    }

    /// Sync native packages to database
    pub fn sync_to_database(&self, packages: &[NativePackage]) -> Result<()> {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|e| {
                IiError::IoError(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    e.to_string(),
                ))
            })?
            .as_secs() as i64;

        // Insert or update native packages
        // Note: Native packages are marked with a special repo name
        for package in packages {
            self.db.execute(
                "INSERT INTO packages (name, version, source_name, source_type, install_mode, install_path, slot, status)
                 VALUES (?, ?, 'native', 'native', 'native', '/usr', 'default', 'installed')
                 ON CONFLICT(name, source_type, source_name, slot) DO UPDATE SET version = excluded.version, updated_at = CURRENT_TIMESTAMP",
                rusqlite::params![
                    package.name,
                    package.version
                ],
            ).map_err(IiError::DatabaseError)?;
        }

        // Remove packages that are no longer installed
        let package_names: Vec<String> = packages.iter().map(|p| p.name.clone()).collect();
        if !package_names.is_empty() {
            let placeholders: Vec<String> = package_names.iter().map(|_| "?".to_string()).collect();
            let sql = format!(
                "DELETE FROM packages WHERE source_type = 'native' AND name NOT IN ({})",
                placeholders.join(",")
            );

            let mut params: Vec<&dyn rusqlite::ToSql> = package_names
                .iter()
                .map(|s| s as &dyn rusqlite::ToSql)
                .collect();
            self.db
                .execute(&sql, params.as_slice())
                .map_err(IiError::DatabaseError)?;
        }

        Ok(())
    }

    /// Check if a package is installed natively
    pub fn is_installed(&self, package_name: &str) -> Result<bool> {
        let count: i64 = self.db.query_row(
            "SELECT COUNT(*) FROM packages WHERE name = ? AND source_type = 'native' AND status = 'installed'",
            [package_name],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    /// Get all native packages
    pub fn get_native_packages(&self) -> Result<Vec<NativePackage>> {
        let mut stmt = self.db.prepare(
            "SELECT name, version FROM packages WHERE source_type = 'native' AND status = 'installed' ORDER BY name"
        )?;

        let packages = stmt.query_map([], |row| {
            Ok(NativePackage {
                name: row.get(0)?,
                version: row.get(1)?,
                source: PackageSource::Native,
            })
        })?;

        packages
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(IiError::from)
    }
}

/// Native package information
#[derive(Debug, Clone)]
pub struct NativePackage {
    /// Package name
    pub name: String,
    /// Package version
    pub version: String,
    /// Package source
    pub source: PackageSource,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_native_tracker_creation() {
        let db = Connection::open_in_memory().unwrap();
        let tracker = NativeTracker::new(db);
        // Just verify it can be created
        assert!(true);
    }
}

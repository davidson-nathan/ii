//! Slot Management Module
//!
//! This module provides functionality for managing package slots,
//! allowing multiple versions of the same package to be installed.

use crate::core::errors::{IiError, Result};
use crate::core::source::{validate_slot_name, PackageSource, SlotInfo};
use rusqlite::Connection;
use std::path::PathBuf;

/// Slot manager for handling package slots
pub struct SlotManager {
    db: Connection,
}

impl SlotManager {
    /// Create a new slot manager
    pub fn new(db: Connection) -> Self {
        Self { db }
    }

    /// Get all slots for a package
    pub fn get_slots(&self, package_name: &str) -> Result<Vec<SlotInfo>> {
        use crate::core::dal::{PackageBinaryRepository, PackageRepository};

        let pkg_repo = PackageRepository::new(&self.db);
        let binary_repo = PackageBinaryRepository::new(&self.db);

        let packages = pkg_repo.list_packages(None, None, Some(package_name), None)?;
        let mut slots = Vec::new();

        for pkg in packages {
            if pkg.name == package_name {
                let binaries = binary_repo.list_by_package_id(pkg.id).ok();
                let binary_path = binaries.and_then(|bins| {
                    bins.into_iter()
                        .find(|b| b.is_primary)
                        .map(|b| b.symlink_path)
                });

                slots.push(SlotInfo {
                    name: pkg.name,
                    slot: pkg.slot,
                    source: format!("{}-{}", pkg.source_type, pkg.source_name)
                        .parse()
                        .unwrap_or(PackageSource::Native),
                    binary_path,
                    version: Some(pkg.version),
                });
            }
        }

        Ok(slots)
    }

    /// Get a specific slot for a package
    pub fn get_slot(&self, package_name: &str, slot_name: &str) -> Result<Option<SlotInfo>> {
        use crate::core::dal::{PackageBinaryRepository, PackageRepository};

        let pkg_repo = PackageRepository::new(&self.db);
        let binary_repo = PackageBinaryRepository::new(&self.db);

        let packages = pkg_repo.list_packages(None, None, Some(package_name), Some(slot_name))?;

        match packages.into_iter().next() {
            Some(pkg) => {
                let binaries = binary_repo.list_by_package_id(pkg.id).ok();
                let binary_path = binaries.and_then(|bins| {
                    bins.into_iter()
                        .find(|b| b.is_primary)
                        .map(|b| b.symlink_path)
                });

                Ok(Some(SlotInfo {
                    name: pkg.name,
                    slot: pkg.slot,
                    source: format!("{}-{}", pkg.source_type, pkg.source_name)
                        .parse()
                        .unwrap_or(PackageSource::Native),
                    binary_path,
                    version: Some(pkg.version),
                }))
            }
            None => Ok(None),
        }
    }

    /// Get the default slot for a package
    pub fn get_default_slot(&self, package_name: &str) -> Result<Option<SlotInfo>> {
        self.get_slot(package_name, "default")
    }

    /// Check if a slot exists for a package
    pub fn slot_exists(&self, package_name: &str, slot_name: &str) -> Result<bool> {
        Ok(self.get_slot(package_name, slot_name)?.is_some())
    }

    /// Check if a source type supports slots
    pub fn source_supports_slots(source: &PackageSource) -> bool {
        source.supports_slots()
    }

    /// Validate a slot name
    pub fn validate_slot_name(name: &str) -> Result<()> {
        validate_slot_name(name).map_err(IiError::ValidationError)
    }

    /// Generate binary name from package name and slot
    pub fn generate_binary_name(package_name: &str, slot: &str) -> String {
        SlotInfo::generate_binary_name(package_name, slot)
    }

    /// Determine the slot to use for installation
    /// Returns the slot name to use (default if no slot specified)
    pub fn determine_slot(
        &self,
        package_name: &str,
        source: &PackageSource,
        requested_slot: Option<&str>,
    ) -> Result<String> {
        // If slot is requested, validate and use it
        if let Some(slot) = requested_slot {
            // Validate slot name
            Self::validate_slot_name(slot)?;

            // Check if source supports slots
            if !SlotManager::source_supports_slots(source) {
                return Err(IiError::InvalidOperation(format!(
                    "Package source '{}' does not support slots",
                    source
                )));
            }

            // Check if slot already exists for non-default source
            if self.slot_exists(package_name, slot)? {
                return Err(IiError::PackageAlreadyInstalled(format!(
                    "{} is already installed in slot '{}'",
                    package_name, slot
                )));
            }

            return Ok(slot.to_string());
        }

        // No slot requested - check if package already exists
        if let Some(existing) = self.get_default_slot(package_name)? {
            // Package exists in default slot
            if existing.source == *source {
                // Same source - already installed
                return Err(IiError::PackageAlreadyInstalled(format!(
                    "{} is already installed",
                    package_name
                )));
            } else {
                // Different source - need to specify slot
                return Err(IiError::InvalidOperation(format!(
                    "{} is already installed from {}. Use --slot to install a different version.",
                    package_name, existing.source
                )));
            }
        }

        // No existing installation - use default slot
        Ok("default".to_string())
    }

    /// Find the binary path for a package (optionally with slot)
    pub fn find_binary(&self, package_name: &str, slot: Option<&str>) -> Result<Option<PathBuf>> {
        let slot_name = slot.unwrap_or("default");

        if let Some(info) = self.get_slot(package_name, slot_name)? {
            if let Some(path_str) = info.binary_path {
                return Ok(Some(PathBuf::from(path_str)));
            }
        }

        Ok(None)
    }
}

/// Conflict policy for handling package conflicts
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConflictPolicy {
    /// Use slots to resolve conflicts (default)
    #[default]
    Slot,
    /// Block installation on conflicts
    Block,
}

impl std::str::FromStr for ConflictPolicy {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "slot" => Ok(ConflictPolicy::Slot),
            "block" => Ok(ConflictPolicy::Block),
            _ => Err(format!("Unknown conflict policy: {}", s)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::schema::SchemaManager;
    use rusqlite::Connection;

    fn create_test_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        // Initialize the v5 schema using SchemaManager
        SchemaManager::initialize(&conn).unwrap();
        conn
    }

    #[test]
    fn test_conflict_policy_from_str() {
        assert_eq!(
            "slot".parse::<ConflictPolicy>().unwrap(),
            ConflictPolicy::Slot
        );
        assert_eq!(
            "block".parse::<ConflictPolicy>().unwrap(),
            ConflictPolicy::Block
        );
    }

    #[test]
    fn test_generate_binary_name() {
        assert_eq!(
            SlotManager::generate_binary_name("firefox", "default"),
            "firefox"
        );
        assert_eq!(
            SlotManager::generate_binary_name("firefox", "nightly"),
            "firefox-nightly"
        );
    }

    #[test]
    fn test_slot_manager_creation() {
        let conn = create_test_db();
        let _manager = SlotManager::new(conn);
    }

    #[test]
    fn test_validate_slot_name_accepts_valid_names() {
        assert!(SlotManager::validate_slot_name("nightly").is_ok());
        assert!(SlotManager::validate_slot_name("esr").is_ok());
        assert!(SlotManager::validate_slot_name("v1.0").is_ok());
        assert!(SlotManager::validate_slot_name("testing_1").is_ok());
    }

    #[test]
    fn test_validate_slot_name_rejects_invalid_names() {
        assert!(SlotManager::validate_slot_name("").is_err());
        assert!(SlotManager::validate_slot_name("has space").is_err());
        assert!(SlotManager::validate_slot_name("has/slash").is_err());
        assert!(SlotManager::validate_slot_name("default").is_err());
    }

    #[test]
    fn test_slot_exists_returns_false_for_missing_slot() {
        let conn = create_test_db();
        let manager = SlotManager::new(conn);

        assert!(!manager.slot_exists("nonexistent", "default").unwrap());
    }

    #[test]
    fn test_slot_exists_returns_true_for_existing_slot() {
        let conn = create_test_db();
        conn.execute(
            "INSERT INTO packages
                (name, version, source_type, source_name, slot, install_path, is_default, status, install_mode)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                "test-pkg",
                "1.0",
                "tar",
                "local-tar",
                "default",
                "/opt/test-pkg",
                "1",
                "installed",
                "user",
            ],
        )
        .unwrap();

        let manager = SlotManager::new(conn);
        assert!(manager.slot_exists("test-pkg", "default").unwrap());
    }

    #[test]
    fn test_get_slots_returns_all_slots_for_package() {
        let conn = create_test_db();
        conn.execute(
            "INSERT INTO packages
                (name, version, source_type, source_name, slot, install_path, is_default, status, install_mode)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                "firefox",
                "120.0",
                "tar",
                "local-tar",
                "default",
                "/opt/firefox-120",
                "1",
                "installed",
                "user",
            ],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO packages
                (name, version, source_type, source_name, slot, install_path, is_default, status, install_mode)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                "firefox",
                "115.0",
                "tar",
                "local-tar",
                "esr",
                "/opt/firefox-115",
                "0",
                "installed",
                "user",
            ],
        )
        .unwrap();

        let manager = SlotManager::new(conn);
        let slots = manager.get_slots("firefox").unwrap();
        assert_eq!(slots.len(), 2);
    }

    #[test]
    fn test_source_supports_slots_delegates_to_package_source() {
        assert!(SlotManager::source_supports_slots(&PackageSource::CrossDeb));
        assert!(SlotManager::source_supports_slots(&PackageSource::CrossRpm));
        assert!(SlotManager::source_supports_slots(&PackageSource::Tar));
        assert!(SlotManager::source_supports_slots(&PackageSource::AppImage));
        assert!(SlotManager::source_supports_slots(&PackageSource::GitHub));
        assert!(SlotManager::source_supports_slots(&PackageSource::GitLab));
        assert!(!SlotManager::source_supports_slots(&PackageSource::Native));
        assert!(!SlotManager::source_supports_slots(&PackageSource::Flatpak));
    }
}

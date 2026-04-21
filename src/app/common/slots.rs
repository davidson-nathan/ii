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
        let mut stmt = self.db.prepare(
            "SELECT name, slot, source, launcher_path, version 
             FROM installed_packages 
             WHERE name = ? 
             ORDER BY slot",
        )?;

        let slots = stmt.query_map([package_name], |row| {
            Ok(SlotInfo {
                name: row.get(0)?,
                slot: row.get(1)?,
                source: row
                    .get::<_, String>(2)?
                    .parse()
                    .unwrap_or(PackageSource::Native),
                binary_path: row.get(3)?,
                version: row.get(4)?,
            })
        })?;

        slots
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(IiError::from)
    }

    /// Get a specific slot for a package
    pub fn get_slot(&self, package_name: &str, slot_name: &str) -> Result<Option<SlotInfo>> {
        let mut stmt = self.db.prepare(
            "SELECT name, slot, source, launcher_path, version 
             FROM installed_packages 
             WHERE name = ? AND slot = ?",
        )?;

        let result = stmt.query_row([package_name, slot_name], |row| {
            Ok(SlotInfo {
                name: row.get(0)?,
                slot: row.get(1)?,
                source: row
                    .get::<_, String>(2)?
                    .parse()
                    .unwrap_or(PackageSource::Native),
                binary_path: row.get(3)?,
                version: row.get(4)?,
            })
        });

        match result {
            Ok(info) => Ok(Some(info)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::from(e)),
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
    use rusqlite::Connection;

    fn create_test_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute(
            "CREATE TABLE installed_packages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                version TEXT NOT NULL,
                repo_name TEXT,
                install_mode TEXT NOT NULL,
                install_date TEXT NOT NULL,
                last_checked TEXT,
                latest_available TEXT,
                install_dir TEXT,
                launcher_path TEXT,
                desktop_entry_path TEXT,
                source TEXT NOT NULL DEFAULT 'native',
                slot TEXT NOT NULL DEFAULT 'default',
                UNIQUE(name, source, slot)
            )",
            [],
        )
        .unwrap();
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
            "INSERT INTO installed_packages
                (name, version, repo_name, install_mode, install_date, source, slot)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            [
                "test-pkg",
                "1.0",
                "test-repo",
                "user",
                "2024-01-01",
                "native",
                "default",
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
            "INSERT INTO installed_packages
                (name, version, repo_name, install_mode, install_date, source, slot)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            [
                "firefox",
                "120.0",
                "core",
                "user",
                "2024-01-01",
                "CrossDeb",
                "default",
            ],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO installed_packages
                (name, version, repo_name, install_mode, install_date, source, slot)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            [
                "firefox",
                "115.0",
                "core",
                "user",
                "2024-01-01",
                "CrossDeb",
                "esr",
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
        assert!(SlotManager::source_supports_slots(&PackageSource::CrossTar));
        assert!(SlotManager::source_supports_slots(&PackageSource::AppImage));
        assert!(SlotManager::source_supports_slots(&PackageSource::GitHub));
        assert!(SlotManager::source_supports_slots(&PackageSource::GitLab));
        assert!(!SlotManager::source_supports_slots(&PackageSource::Native));
        assert!(!SlotManager::source_supports_slots(&PackageSource::Flatpak));
    }
}

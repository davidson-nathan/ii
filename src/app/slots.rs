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
        validate_slot_name(name).map_err(|e| IiError::ValidationError(e))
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    /// Use slots to resolve conflicts (default)
    Slot,
    /// Block installation on conflicts
    Block,
}

impl Default for ConflictPolicy {
    fn default() -> Self {
        ConflictPolicy::Slot
    }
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
}

//! Conflict Detection Module
//!
//! This module provides functionality for detecting and handling conflicts
//! between package installations.

use crate::app::common::slots::ConflictPolicy;
use crate::core::errors::{IiError, Result};
use crate::core::source::{PackageSource, SlotInfo};
use rusqlite::Connection;

/// Conflict detector for package installations
pub struct ConflictDetector {
    db: Connection,
    policy: ConflictPolicy,
}

impl ConflictDetector {
    /// Create a new conflict detector
    pub fn new(db: Connection, policy: ConflictPolicy) -> Self {
        Self { db, policy }
    }

    /// Check for conflicts when installing a package
    /// Returns None if no conflict, Some(error) if conflict detected
    pub fn check_conflict(
        &self,
        package_name: &str,
        source: &PackageSource,
        slot: &str,
    ) -> Result<Option<IiError>> {
        // Query for existing package with same name
        let mut stmt = self
            .db
            .prepare("SELECT name, slot, source, version FROM installed_packages WHERE name = ?")?;

        let existing: Vec<SlotInfo> = stmt
            .query_map([package_name], |row| {
                Ok(SlotInfo {
                    name: row.get(0)?,
                    slot: row.get(1)?,
                    source: row
                        .get::<_, String>(2)?
                        .parse()
                        .unwrap_or(PackageSource::Native),
                    binary_path: None,
                    version: row.get(3)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;

        if existing.is_empty() {
            // No existing package - no conflict
            return Ok(None);
        }

        // Check if there's a conflict based on policy
        match self.policy {
            ConflictPolicy::Block => {
                // Block any installation if package exists
                let _existing_info = &existing[0];
                Ok(Some(IiError::PackageAlreadyInstalled(format!(
                    "{} is already installed",
                    package_name
                ))))
            }
            ConflictPolicy::Slot => {
                // Check if we can use slots to resolve
                if self.can_use_slot(&existing, source, slot) {
                    Ok(None)
                } else {
                    // Cannot resolve via slots
                    let _existing_info = &existing[0];
                    Ok(Some(IiError::PackageAlreadyInstalled(format!(
                        "{} is already installed",
                        package_name
                    ))))
                }
            }
        }
    }

    /// Check if the conflict can be resolved using slots
    fn can_use_slot(&self, existing: &[SlotInfo], source: &PackageSource, slot: &str) -> bool {
        // Source must support slots
        if !source.supports_slots() {
            return false;
        }

        // Check if this specific slot already exists
        for existing_slot in existing {
            if existing_slot.slot == slot && existing_slot.source == *source {
                // Same source, same slot - conflict
                return false;
            }
        }

        // Can use slot if:
        // 1. Different source, or
        // 2. Same source but different slot
        true
    }

    /// Generate a pacman-style error message (without mentioning slots)
    pub fn generate_error_message(&self, package_name: &str) -> String {
        format!("{} is already installed", package_name)
    }

    /// Check if a specific slot exists for a package
    pub fn slot_exists(&self, package_name: &str, slot: &str) -> Result<bool> {
        let count: i64 = self.db.query_row(
            "SELECT COUNT(*) FROM installed_packages WHERE name = ? AND slot = ?",
            rusqlite::params![package_name, slot],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    /// Get all existing installations of a package
    pub fn get_existing(&self, package_name: &str) -> Result<Vec<SlotInfo>> {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_error_message() {
        let db = Connection::open_in_memory().unwrap();
        let detector = ConflictDetector::new(db, ConflictPolicy::Slot);

        assert_eq!(
            detector.generate_error_message("firefox"),
            "firefox is already installed"
        );
    }

    #[test]
    fn test_conflict_policy_default() {
        assert_eq!(ConflictPolicy::default(), ConflictPolicy::Slot);
    }
}

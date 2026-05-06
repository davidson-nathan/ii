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
        use crate::core::dal::PackageRepository;

        // Query for existing package with same name
        let pkg_repo = PackageRepository::new(&self.db);
        let packages = pkg_repo.list_packages(None, None, Some(package_name), None)?;

        let existing: Vec<SlotInfo> = packages
            .into_iter()
            .map(|pkg| SlotInfo {
                name: pkg.name,
                slot: pkg.slot,
                source: format!("{}-{}", pkg.source_type, pkg.source_name)
                    .parse()
                    .unwrap_or(PackageSource::Native),
                binary_path: None,
                version: Some(pkg.version),
            })
            .collect();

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
        use crate::core::dal::PackageRepository;

        let pkg_repo = PackageRepository::new(&self.db);
        let packages = pkg_repo.list_packages(None, None, Some(package_name), Some(slot))?;
        Ok(!packages.is_empty())
    }

    /// Get all existing installations of a package
    pub fn get_existing(&self, package_name: &str) -> Result<Vec<SlotInfo>> {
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

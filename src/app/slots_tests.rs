//! Integration tests for Phase 2C: Source Tracking & Slot System
//!
//! These tests verify the slot and source tracking functionality
//! by testing the internal modules without running the CLI binary.
//!
//! Run with: cargo test --lib

#[cfg(test)]
mod slot_tests {
    use crate::app::common::slots::SlotManager;
    use rusqlite::Connection;

    /// Create a test database with the schema
    fn create_test_db() -> Connection {
        // Use in-memory database for tests
        let conn = Connection::open_in_memory().unwrap();

        // Create the installed_packages table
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

    /// Test SlotManager can be created
    #[test]
    fn test_slot_manager_creation() {
        let conn = create_test_db();
        let _manager = SlotManager::new(conn);
    }

    /// Test validate_slot_name accepts valid names
    #[test]
    fn test_validate_slot_name_valid() {
        // Note: "default" is a reserved name and cannot be used
        assert!(SlotManager::validate_slot_name("nightly").is_ok());
        assert!(SlotManager::validate_slot_name("esr").is_ok());
        assert!(SlotManager::validate_slot_name("v1.0").is_ok());
        assert!(SlotManager::validate_slot_name("testing_1").is_ok());
    }

    /// Test validate_slot_name rejects invalid names
    #[test]
    fn test_validate_slot_name_invalid() {
        assert!(SlotManager::validate_slot_name("").is_err());
        assert!(SlotManager::validate_slot_name("has space").is_err());
        assert!(SlotManager::validate_slot_name("has/slash").is_err());
        // "default" is reserved
        assert!(SlotManager::validate_slot_name("default").is_err());
    }

    /// Test slot_exists returns false for non-existent slots
    #[test]
    fn test_slot_exists_false() {
        let conn = create_test_db();
        let manager = SlotManager::new(conn);

        assert!(!manager.slot_exists("nonexistent", "default").unwrap());
    }

    /// Test slot_exists returns true after inserting a package
    #[test]
    fn test_slot_exists_true() {
        let conn = create_test_db();

        // Insert a test package BEFORE creating the manager
        conn.execute(
            "INSERT INTO installed_packages (name, version, repo_name, install_mode, install_date, source, slot)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            ["test-pkg", "1.0", "test-repo", "user", "2024-01-01", "native", "default"],
        ).unwrap();

        let manager = SlotManager::new(conn);
        assert!(manager.slot_exists("test-pkg", "default").unwrap());
    }

    /// Test get_slots returns all slots for a package
    #[test]
    fn test_get_slots() {
        let conn = create_test_db();

        // Insert test packages with different slots BEFORE creating the manager
        conn.execute(
            "INSERT INTO installed_packages (name, version, repo_name, install_mode, install_date, source, slot)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            ["firefox", "120.0", "core", "user", "2024-01-01", "CrossDeb", "default"],
        ).unwrap();

        conn.execute(
            "INSERT INTO installed_packages (name, version, repo_name, install_mode, install_date, source, slot)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            ["firefox", "115.0", "core", "user", "2024-01-01", "CrossDeb", "esr"],
        ).unwrap();

        let manager = SlotManager::new(conn);
        let slots = manager.get_slots("firefox").unwrap();
        assert_eq!(slots.len(), 2);
    }

    /// Test generate_binary_name for default slot
    #[test]
    fn test_generate_binary_name_default() {
        let name = SlotManager::generate_binary_name("firefox", "default");
        assert_eq!(name, "firefox");
    }

    /// Test generate_binary_name for non-default slot
    #[test]
    fn test_generate_binary_name_named() {
        let name = SlotManager::generate_binary_name("firefox", "nightly");
        assert_eq!(name, "firefox-nightly");
    }
}

#[cfg(test)]
mod source_tests {
    use crate::core::source::PackageSource;

    /// Test PackageSource supports_slots
    #[test]
    fn test_source_supports_slots() {
        // These support slots
        assert!(PackageSource::CrossDeb.supports_slots());
        assert!(PackageSource::CrossRpm.supports_slots());
        assert!(PackageSource::CrossTar.supports_slots());
        assert!(PackageSource::AppImage.supports_slots());
        assert!(PackageSource::GitHub.supports_slots());
        assert!(PackageSource::GitLab.supports_slots());

        // Native doesn't support slots (simplified - may change)
        assert!(!PackageSource::Native.supports_slots());
    }

    /// Test PackageSource display
    #[test]
    fn test_source_display() {
        assert_eq!(PackageSource::Native.to_string(), "Native");
        assert_eq!(PackageSource::CrossDeb.to_string(), "Cross-DEB");
        assert_eq!(PackageSource::Flatpak.to_string(), "Flatpak");
    }

    /// Test PackageSource parse
    #[test]
    fn test_source_from_str() {
        assert_eq!(
            "native".parse::<PackageSource>().unwrap(),
            PackageSource::Native
        );
        assert_eq!(
            "cross-deb".parse::<PackageSource>().unwrap(),
            PackageSource::CrossDeb
        );
        assert_eq!(
            "flatpak".parse::<PackageSource>().unwrap(),
            PackageSource::Flatpak
        );
    }
}

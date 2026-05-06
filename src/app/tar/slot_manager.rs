use rusqlite::Connection;

use crate::app::tar::{TarInstallError, TarInstallResult};
use crate::core::dal::PackageRepository;
use crate::core::errors::IiError;
use crate::core::source::validate_slot_name;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TarSlotInfo {
    pub id: i64,
    pub package_name: String,
    pub slot_name: String,
    pub version: String,
    pub install_path: String,
    pub is_default: bool,
}

#[derive(Debug)]
pub struct SlotManager {
    db: Connection,
}

impl SlotManager {
    pub fn new(db: Connection) -> Self {
        Self { db }
    }

    pub fn validate_slot(slot_name: &str) -> TarInstallResult<()> {
        if slot_name == "default" {
            return Ok(());
        }
        validate_slot_name(slot_name).map_err(TarInstallError::InvalidMetadata)
    }

    pub fn create_slot(
        &self,
        package_name: &str,
        slot_name: &str,
        version: &str,
        install_path: &str,
        is_default: bool,
    ) -> TarInstallResult<i64> {
        Self::validate_slot(slot_name)?;

        // Check if package already exists
        let pkg_repo = PackageRepository::new(&self.db);
        let existing = pkg_repo.get_by_identity(
            package_name,
            "tar",
            "local-tar",
            slot_name,
        )?;

        if let Some(mut pkg) = existing {
            // Update existing package
            pkg.version = version.to_string();
            pkg.install_path = install_path.to_string();
            pkg.is_default = is_default;
            let id = pkg_repo.upsert(&pkg).map_err(TarInstallError::Ii)?;
            Ok(id)
        } else {
            // Create new package - use new() with Tar SourceType
            let pkg = crate::core::models::Package::new(
                package_name.to_string(),
                version.to_string(),
                crate::core::models::SourceType::Tar,
                "local-tar".to_string(),
                install_path.to_string(),
            );
            let mut pkg = pkg;
            pkg.slot = slot_name.to_string();
            pkg.is_default = is_default;
            pkg.status = crate::core::models::PackageStatus::Installed;
            pkg_repo.upsert(&pkg).map_err(TarInstallError::Ii)
        }
    }

    pub fn list_slots(&self, package_name: &str) -> TarInstallResult<Vec<TarSlotInfo>> {
        let pkg_repo = PackageRepository::new(&self.db);
        let packages = pkg_repo.list_packages(
            Some("installed"),
            Some("tar"),
            Some(package_name),
            None,
        ).map_err(TarInstallError::Ii)?;

        let mut slots = Vec::new();
        for pkg in packages {
            if pkg.name == package_name {
                slots.push(TarSlotInfo {
                    id: pkg.id,
                    package_name: pkg.name,
                    slot_name: pkg.slot.clone(),
                    version: pkg.version,
                    install_path: pkg.install_path,
                    is_default: pkg.is_default,
                });
            }
        }
        Ok(slots)
    }

    pub fn get_slot(
        &self,
        package_name: &str,
        slot_name: &str,
    ) -> TarInstallResult<Option<TarSlotInfo>> {
        let pkg_repo = PackageRepository::new(&self.db);
        let package = pkg_repo.get_by_identity(
            package_name,
            "tar",
            "local-tar",
            slot_name,
        ).map_err(TarInstallError::Ii)?;

        match package {
            Some(pkg) => Ok(Some(TarSlotInfo {
                id: pkg.id,
                package_name: pkg.name,
                slot_name: pkg.slot.clone(),
                version: pkg.version,
                install_path: pkg.install_path,
                is_default: pkg.is_default,
            })),
            None => Ok(None),
        }
    }

    pub fn set_default(&self, package_name: &str, slot_name: &str) -> TarInstallResult<()> {
        Self::validate_slot(slot_name)?;
        let pkg_repo = PackageRepository::new(&self.db);
        pkg_repo.set_default(package_name, slot_name).map_err(TarInstallError::Ii)?;
        Ok(())
    }

    pub fn remove_slot(&self, package_name: &str, slot_name: &str) -> TarInstallResult<()> {
        let pkg_repo = PackageRepository::new(&self.db);
        let package = pkg_repo.get_by_identity(
            package_name,
            "tar",
            "local-tar",
            slot_name,
        ).map_err(TarInstallError::Ii)?;

        match package {
            Some(pkg) => {
                pkg_repo.delete(pkg.id).map_err(TarInstallError::Ii)?;
                Ok(())
            }
            None => Err(TarInstallError::Ii(IiError::PackageNotInstalled(format!(
                "Package '{}' with slot '{}' not found",
                package_name, slot_name
            )))),
        }
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::SlotManager;
    use crate::core::schema::SchemaManager;

    #[test]
    fn validates_default_slot() {
        assert!(SlotManager::validate_slot("default").is_ok());
    }

    #[test]
    fn creates_and_lists_slots() {
        let db = Connection::open_in_memory().unwrap();
        SchemaManager::initialize(&db).unwrap();
        let manager = SlotManager::new(db);

        // Create a package with default slot
        manager.create_slot("go", "default", "1.22", "/tmp/go", true).unwrap();

        // List slots - should return the package as a "slot"
        let slots = manager.list_slots("go").unwrap();
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].slot_name, "default");
        assert!(slots[0].is_default);

        // Create another slot
        manager.create_slot("go", "1.21", "1.21", "/tmp/go-1.21", false).unwrap();

        let slots = manager.list_slots("go").unwrap();
        assert_eq!(slots.len(), 2);
    }
}
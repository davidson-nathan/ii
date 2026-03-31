use rusqlite::{params, Connection};

use crate::app::tar_install::{TarInstallError, TarInstallResult};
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
        self.db.execute(
            "INSERT INTO tar_slots (package_name, slot_name, version, install_path, is_default)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(package_name, slot_name)
             DO UPDATE SET version = excluded.version, install_path = excluded.install_path, is_default = excluded.is_default",
            params![package_name, slot_name, version, install_path, if is_default { 1 } else { 0 }],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn list_slots(&self, package_name: &str) -> TarInstallResult<Vec<TarSlotInfo>> {
        let mut stmt = self.db.prepare(
            "SELECT id, package_name, slot_name, version, install_path, is_default
             FROM tar_slots
             WHERE package_name = ?
             ORDER BY slot_name",
        )?;
        let rows = stmt.query_map([package_name], |row| {
            Ok(TarSlotInfo {
                id: row.get(0)?,
                package_name: row.get(1)?,
                slot_name: row.get(2)?,
                version: row.get(3)?,
                install_path: row.get(4)?,
                is_default: row.get::<_, i64>(5)? != 0,
            })
        })?;
        let mut slots = Vec::new();
        for row in rows {
            slots.push(row?);
        }
        Ok(slots)
    }

    pub fn get_slot(
        &self,
        package_name: &str,
        slot_name: &str,
    ) -> TarInstallResult<Option<TarSlotInfo>> {
        let mut stmt = self.db.prepare(
            "SELECT id, package_name, slot_name, version, install_path, is_default
             FROM tar_slots
             WHERE package_name = ? AND slot_name = ?
             LIMIT 1",
        )?;
        let result = stmt.query_row(params![package_name, slot_name], |row| {
            Ok(TarSlotInfo {
                id: row.get(0)?,
                package_name: row.get(1)?,
                slot_name: row.get(2)?,
                version: row.get(3)?,
                install_path: row.get(4)?,
                is_default: row.get::<_, i64>(5)? != 0,
            })
        });
        match result {
            Ok(slot) => Ok(Some(slot)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(error) => Err(TarInstallError::Database(error)),
        }
    }

    pub fn set_default(&self, package_name: &str, slot_name: &str) -> TarInstallResult<()> {
        Self::validate_slot(slot_name)?;
        self.db.execute(
            "UPDATE tar_slots SET is_default = CASE WHEN slot_name = ? THEN 1 ELSE 0 END WHERE package_name = ?",
            params![slot_name, package_name],
        )?;
        self.db.execute(
            "UPDATE tar_packages SET is_default = CASE WHEN slot = ? THEN 1 ELSE 0 END WHERE name = ?",
            params![slot_name, package_name],
        )?;
        Ok(())
    }

    pub fn remove_slot(&self, package_name: &str, slot_name: &str) -> TarInstallResult<()> {
        self.db.execute(
            "DELETE FROM tar_slots WHERE package_name = ? AND slot_name = ?",
            params![package_name, slot_name],
        )?;
        Ok(())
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
        manager
            .create_slot("go", "1.22", "1.22.5", "/tmp/go-1.22", true)
            .unwrap();

        let slots = manager.list_slots("go").unwrap();
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].slot_name, "1.22");
        assert!(slots[0].is_default);
    }
}

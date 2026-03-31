use std::path::PathBuf;
use std::process::Command;

use rusqlite::{params, Connection};

use crate::app::tar_install::{TarInstallError, TarInstallResult};

#[derive(Debug)]
pub struct SlotRunner {
    db: Connection,
}

impl SlotRunner {
    pub fn new(db: Connection) -> Self {
        Self { db }
    }

    pub fn run(&self, package_with_slot: &str, args: &[String]) -> TarInstallResult<i32> {
        let (package_name, slot_name) = parse_package_slot(package_with_slot);
        let slot = slot_name.as_deref().unwrap_or("default");
        self.run_slot(&package_name, slot, args)
    }

    pub fn run_slot(
        &self,
        package_name: &str,
        slot_name: &str,
        args: &[String],
    ) -> TarInstallResult<i32> {
        let binary_path = self.resolve_binary_path(package_name, slot_name)?;
        let status = Command::new(&binary_path).args(args).status()?;
        Ok(status.code().unwrap_or(1))
    }

    fn resolve_binary_path(
        &self,
        package_name: &str,
        slot_name: &str,
    ) -> TarInstallResult<PathBuf> {
        let row = if slot_name == "default" {
            self.db.query_row(
                "SELECT install_path FROM tar_slots WHERE package_name = ? AND is_default = 1 LIMIT 1",
                [package_name],
                |row| row.get::<_, String>(0),
            )
        } else {
            self.db.query_row(
                "SELECT install_path FROM tar_slots WHERE package_name = ? AND slot_name = ? LIMIT 1",
                params![package_name, slot_name],
                |row| row.get::<_, String>(0),
            )
        };

        let install_path = match row {
            Ok(value) => value,
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                return Err(TarInstallError::Install(format!(
                    "slot '{}' for package '{}' is not installed",
                    slot_name, package_name
                )))
            }
            Err(error) => return Err(TarInstallError::Database(error)),
        };

        let primary = PathBuf::from(&install_path).join("bin").join(package_name);
        if primary.exists() {
            return Ok(primary);
        }
        let fallback = PathBuf::from(&install_path).join(package_name);
        if fallback.exists() {
            return Ok(fallback);
        }

        Err(TarInstallError::Install(format!(
            "no executable found for '{}' in {}",
            package_name, install_path
        )))
    }
}

pub fn parse_package_slot(value: &str) -> (String, Option<String>) {
    if let Some((package_name, slot_name)) = value.split_once('@') {
        (package_name.to_string(), Some(slot_name.to_string()))
    } else {
        (value.to_string(), None)
    }
}

#[cfg(test)]
mod tests {
    use super::parse_package_slot;

    #[test]
    fn parses_package_without_slot() {
        assert_eq!(parse_package_slot("go"), ("go".to_string(), None));
    }

    #[test]
    fn parses_package_with_slot() {
        assert_eq!(
            parse_package_slot("go@1.22"),
            ("go".to_string(), Some("1.22".to_string()))
        );
    }
}

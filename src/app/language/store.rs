use super::{adapter::Artifact, slots::Inventory, LanguageTarget};
use crate::core::dal::PackageRepository;
use crate::core::errors::Result;
use crate::core::models::{InstallMode, Package, SourceType};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LanguageRecord {
    pub target: LanguageTarget,
    pub artifact: Artifact,
    pub slot: String,
    pub inventory: Inventory,
    pub binaries: Vec<String>,
    #[serde(default)]
    pub pnpm_version: Option<String>,
    #[serde(default)]
    pub native_owned: Vec<String>,
    #[serde(default)]
    pub native_baseline: Vec<String>,
    pub environment: Vec<(String, String)>,
}

pub fn save(
    db: &Connection,
    record: &LanguageRecord,
    path: &std::path::Path,
    default: bool,
) -> Result<()> {
    let mut pkg = Package::new(
        record.target.ecosystem.clone(),
        record.artifact.version.clone(),
        SourceType::Language,
        record.target.ecosystem.clone(),
        path.to_string_lossy().into_owned(),
    );
    pkg.slot = record.slot.clone();
    pkg.install_mode = if record.target.system {
        InstallMode::System
    } else {
        InstallMode::User
    };
    pkg.is_default = default;
    let id = PackageRepository::new(db).upsert(&pkg)?;
    db.execute("INSERT INTO language_details(package_id, details) VALUES (?, ?) ON CONFLICT(package_id) DO UPDATE SET details=excluded.details",
        params![id, serde_json::to_string(record)?])?;
    Ok(())
}

pub fn list(db: &Connection, name: Option<&str>) -> Result<Vec<(LanguageRecord, bool)>> {
    let mut stmt = db.prepare("SELECT d.details, p.is_default FROM language_details d JOIN packages p ON p.id=d.package_id WHERE p.source_type='language' AND (?1 IS NULL OR p.name=?1) ORDER BY p.name, p.slot")?;
    let rows = stmt.query_map([name], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?))
    })?;
    rows.map(|row| {
        let (json, default) = row?;
        Ok((serde_json::from_str(&json)?, default))
    })
    .collect()
}

pub fn delete(db: &Connection, name: &str, slot: &str) -> Result<()> {
    db.execute("DELETE FROM packages WHERE source_type='language' AND source_name=?1 AND name=?1 AND slot=?2", params![name, slot])?;
    Ok(())
}

pub fn set_default(db: &Connection, name: &str, slot: &str) -> Result<()> {
    db.execute("UPDATE packages SET is_default=CASE WHEN slot=?2 THEN 1 ELSE 0 END WHERE source_type='language' AND name=?1", params![name, slot])?;
    Ok(())
}

pub fn exists(db: &Connection, name: &str, slot: &str) -> Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM packages WHERE source_type='language' AND name=?1 AND slot=?2",
            params![name, slot],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

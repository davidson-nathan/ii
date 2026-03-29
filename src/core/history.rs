use chrono::{DateTime, Utc};
use rusqlite::Connection;
use std::path::Path;
use std::str::FromStr;

use crate::core::errors::IiError;
use crate::core::DbResultExt;

/// Action types for history tracking
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Install,
    Remove,
    InstallSys,
    Purge,
}

impl Action {
    /// Convert action to a string representation for database storage
    pub fn as_str(&self) -> &'static str {
        match self {
            Action::Install => "install",
            Action::Remove => "remove",
            Action::InstallSys => "install-sys",
            Action::Purge => "purge",
        }
    }
}

impl FromStr for Action {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "install" => Ok(Action::Install),
            "remove" => Ok(Action::Remove),
            "install-sys" | "installsys" => Ok(Action::InstallSys),
            "purge" => Ok(Action::Purge),
            _ => Err(format!("Unknown action: {}", s)),
        }
    }
}

/// History entry structure
#[derive(Debug, Clone)]
pub struct Operation {
    pub id: i64,
    pub action: Action,
    pub package: String,
    pub timestamp: DateTime<Utc>,
    pub success: bool,
    pub output: Option<String>,
}

/// Package information from installed_packages table
#[derive(Debug, Clone)]
pub struct PackageInfo {
    pub id: i64,
    pub name: String,
    pub version: String,
    pub repo_name: String,
    pub install_mode: String,
    pub install_date: String,
    pub last_checked: Option<String>,
    pub latest_available: Option<String>,
    pub install_dir: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
    pub source: String,
    pub slot: String,
}

impl PackageInfo {
    /// Check if an update is available
    pub fn has_update(&self) -> bool {
        match &self.latest_available {
            Some(latest) => latest != &self.version,
            None => false,
        }
    }
}

/// History manager for SQLite operations
#[derive(Debug)]
pub struct History {
    pub db: Connection,
}

impl History {
    /// Create a new History instance
    pub fn new(db_path: &Path) -> Result<Self, IiError> {
        let db = Connection::open(db_path).to_db_result()?;
        Ok(Self { db })
    }

    /// Initialize the database schema
    pub fn init(&self) -> Result<(), IiError> {
        self.db
            .execute(
                "CREATE TABLE IF NOT EXISTS operations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                action TEXT NOT NULL,
                package TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                success INTEGER NOT NULL,
                output TEXT
            )",
                [],
            )
            .to_db_result()?;

        self.db
            .execute(
                "CREATE INDEX IF NOT EXISTS idx_operations_package ON operations(package)",
                [],
            )
            .to_db_result()?;

        self.db
            .execute(
                "CREATE INDEX IF NOT EXISTS idx_operations_timestamp ON operations(timestamp)",
                [],
            )
            .to_db_result()?;

        Ok(())
    }

    /// Record an operation
    pub fn record(
        &self,
        action: Action,
        package: &str,
        success: bool,
        output: Option<&str>,
    ) -> Result<i64, IiError> {
        let timestamp = Utc::now().to_rfc3339();
        let output_str = output.map(|s| s.to_string());

        let mut stmt = self.db.prepare(
            "INSERT INTO operations (action, package, timestamp, success, output) VALUES (?, ?, ?, ?, ?)"
        ).to_db_result()?;

        stmt.execute(rusqlite::params![
            action.as_str(),
            package,
            timestamp,
            if success { 1 } else { 0 },
            output_str
        ])
        .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Record an install operation
    pub fn record_install(&self, package: &str) -> Result<i64, IiError> {
        self.record(Action::Install, package, true, None)
    }

    /// Record a remove operation
    pub fn record_remove(&self, package: &str) -> Result<i64, IiError> {
        self.record(Action::Remove, package, true, None)
    }

    /// Record a purge operation
    pub fn record_purge(&self, package: &str) -> Result<i64, IiError> {
        self.record(Action::Purge, package, true, None)
    }

    /// List operations with optional limit
    pub fn list(&self, limit: Option<usize>) -> Result<Vec<Operation>, IiError> {
        let limit = limit.unwrap_or(50);

        let mut stmt = self.db.prepare(
            "SELECT id, action, package, timestamp, success, output FROM operations ORDER BY id DESC LIMIT ?"
        ).to_db_result()?;

        let rows = stmt
            .query_map([limit as i64], |row| {
                let action_str: String = row.get(1)?;
                let action = action_str
                    .parse()
                    .map_err(|e: String| rusqlite::Error::ToSqlConversionFailure(e.into()))?;
                let timestamp_str: String = row.get(3)?;
                let timestamp = timestamp_str.parse().map_err(|e: chrono::ParseError| {
                    rusqlite::Error::ToSqlConversionFailure(e.into())
                })?;
                Ok(Operation {
                    id: row.get(0)?,
                    action,
                    package: row.get(2)?,
                    timestamp,
                    success: row.get::<_, i32>(4)? != 0,
                    output: row.get(5)?,
                })
            })
            .to_db_result()?;

        let mut operations = Vec::new();
        for op in rows {
            operations.push(op.to_db_result()?);
        }

        Ok(operations)
    }

    /// Get a specific operation by ID
    pub fn get(&self, id: i64) -> Result<Operation, IiError> {
        let mut stmt = self.db.prepare(
            "SELECT id, action, package, timestamp, success, output FROM operations WHERE id = ?"
        ).to_db_result()?;

        stmt.query_row([id], |row| {
            let action_str: String = row.get(1)?;
            let action = action_str
                .parse()
                .map_err(|e: String| rusqlite::Error::ToSqlConversionFailure(e.into()))?;
            let timestamp_str: String = row.get(3)?;
            let timestamp = timestamp_str.parse().map_err(|e: chrono::ParseError| {
                rusqlite::Error::ToSqlConversionFailure(e.into())
            })?;
            Ok(Operation {
                id: row.get(0)?,
                action,
                package: row.get(2)?,
                timestamp,
                success: row.get::<_, i32>(4)? != 0,
                output: row.get(5)?,
            })
        })
        .map_err(IiError::DatabaseError)
    }

    /// Undo an operation (reverse action)
    pub fn undo(&mut self, id: i64) -> Result<Operation, IiError> {
        let tx = self.db.transaction()?;

        let operation = tx.query_row(
            "SELECT id, action, package, timestamp, success, output FROM operations WHERE id = ?",
            [id],
            |row| {
                Ok(Operation {
                    id: row.get(0)?,
                    action: row.get::<_, String>(1)?.parse().map_err(|e| {
                        rusqlite::Error::ToSqlConversionFailure(Box::<dyn std::error::Error + Send + Sync>::from(e))
                    })?,
                    package: row.get(2)?,
                    timestamp: row.get::<_, String>(3)?.parse().map_err(|e: chrono::ParseError| rusqlite::Error::ToSqlConversionFailure(e.into()))?,
                    success: row.get::<_, i32>(4)? != 0,
                    output: row.get(5)?,
                })
            }
        ).to_db_result()?;

        // Record the undo operation
        let undo_action = match operation.action {
            Action::Install => Action::Remove,
            Action::Remove => Action::Install,
            Action::InstallSys => Action::Remove,
            Action::Purge => Action::Install,
        };

        tx.execute(
            "INSERT INTO operations (action, package, timestamp, success, output) VALUES (?, ?, ?, ?, ?)",
            rusqlite::params![undo_action.as_str(), &operation.package, chrono::Utc::now().to_rfc3339(), 1, None as Option<String>]
        ).to_db_result()?;

        tx.commit().to_db_result()?;

        Ok(operation)
    }

    /// Get operations for a specific package
    pub fn get_package_history(&self, package: &str) -> Result<Vec<Operation>, IiError> {
        let mut stmt = self.db.prepare(
            "SELECT id, action, package, timestamp, success, output FROM operations WHERE package = ? ORDER BY id DESC"
        ).to_db_result()?;

        let rows = stmt
            .query_map([package], |row| {
                let action_str: String = row.get(1)?;
                let action = action_str
                    .parse()
                    .map_err(|e: String| rusqlite::Error::ToSqlConversionFailure(e.into()))?;
                let timestamp_str: String = row.get(3)?;
                let timestamp = timestamp_str.parse().map_err(|e: chrono::ParseError| {
                    rusqlite::Error::ToSqlConversionFailure(e.into())
                })?;
                Ok(Operation {
                    id: row.get(0)?,
                    action,
                    package: row.get(2)?,
                    timestamp,
                    success: row.get::<_, i32>(4)? != 0,
                    output: row.get(5)?,
                })
            })
            .to_db_result()?;

        let mut operations = Vec::new();
        for op in rows {
            operations.push(op.to_db_result()?);
        }

        Ok(operations)
    }

    /// Get count of operations
    pub fn count(&self) -> Result<i64, IiError> {
        self.db
            .query_row("SELECT COUNT(*) FROM operations", [], |row| row.get(0))
            .map_err(IiError::DatabaseError)
    }

    /// Clear all operations
    pub fn clear(&self) -> Result<(), IiError> {
        self.db
            .execute("DELETE FROM operations", [])
            .to_db_result()?;
        Ok(())
    }

    /// Record an installed package with repo_name FK
    #[allow(clippy::too_many_arguments)]
    pub fn record_package(
        &self,
        repo_name: &str,
        name: &str,
        version: &str,
        install_mode: &str,
        install_dir: Option<&str>,
        launcher_path: Option<&str>,
        desktop_entry_path: Option<&str>,
    ) -> Result<i64, IiError> {
        let install_date = Utc::now().to_rfc3339();

        let mut stmt = self.db.prepare(
        "INSERT INTO installed_packages (name, version, repo_name, install_mode, install_date, last_checked, latest_available, install_dir, launcher_path, desktop_entry_path)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
    ).to_db_result()?;

        stmt.execute(rusqlite::params![
            name,
            version,
            repo_name,
            install_mode,
            install_date,
            None::<String>,
            None::<String>,
            install_dir,
            launcher_path,
            desktop_entry_path,
        ])
        .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Update package version after update
    pub fn update_package_version(&self, name: &str, new_version: &str) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE installed_packages SET version = ?, last_checked = ? WHERE name = ?",
                rusqlite::params![new_version, Utc::now().to_rfc3339(), name],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Update latest available version for a package
    pub fn update_package_latest(&self, name: &str, latest_version: &str) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE installed_packages SET latest_available = ?, last_checked = ? WHERE name = ?",
                rusqlite::params![latest_version, Utc::now().to_rfc3339(), name],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Get all installed packages
    pub fn list_packages(&self) -> Result<Vec<PackageInfo>, IiError> {
        let mut stmt = self.db.prepare(
        "SELECT id, name, version, repo_name, install_mode, install_date, last_checked, latest_available, install_dir, launcher_path, desktop_entry_path, source, slot
        FROM installed_packages ORDER BY name"
    ).to_db_result()?;

        let rows = stmt
            .query_map([], |row| {
                Ok(PackageInfo {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    version: row.get(2)?,
                    repo_name: row.get(3)?,
                    install_mode: row.get(4)?,
                    install_date: row.get(5)?,
                    last_checked: row.get(6)?,
                    latest_available: row.get(7)?,
                    install_dir: row.get(8)?,
                    launcher_path: row.get(9)?,
                    desktop_entry_path: row.get(10)?,
                    source: row.get(11)?,
                    slot: row.get(12)?,
                })
            })
            .to_db_result()?;

        let mut packages = Vec::new();
        for pkg in rows {
            packages.push(pkg.to_db_result()?);
        }

        Ok(packages)
    }

    /// Get a specific package by name
    pub fn get_package(&self, name: &str) -> Result<Option<PackageInfo>, IiError> {
        let mut stmt = self.db.prepare(
        "SELECT id, name, version, repo_name, install_mode, install_date, last_checked, latest_available, install_dir, launcher_path, desktop_entry_path, source, slot
        FROM installed_packages WHERE name = ?"
    ).to_db_result()?;

        let result = stmt.query_row([name], |row| {
            Ok(PackageInfo {
                id: row.get(0)?,
                name: row.get(1)?,
                version: row.get(2)?,
                repo_name: row.get(3)?,
                install_mode: row.get(4)?,
                install_date: row.get(5)?,
                last_checked: row.get(6)?,
                latest_available: row.get(7)?,
                install_dir: row.get(8)?,
                launcher_path: row.get(9)?,
                desktop_entry_path: row.get(10)?,
                source: row.get(11)?,
                slot: row.get(12)?,
            })
        });

        match result {
            Ok(pkg) => Ok(Some(pkg)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Remove a package record
    pub fn remove_package(&self, name: &str) -> Result<(), IiError> {
        self.db
            .execute("DELETE FROM installed_packages WHERE name = ?", [name])
            .to_db_result()?;
        Ok(())
    }
}

/// Version comparison result
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionCompare {
    /// First version is greater (update available)
    Greater,
    /// Versions are equal (up to date)
    Equal,
    /// Second version is greater (outdated repo)
    Lesser,
}

/// Compare two version strings handling different package formats
///
/// Supports:
/// - RPM versions (with tilde and caret separators)
/// - DEB versions (with epoch and debian revision)
/// - SemVer (major.minor.patch[-prerelease][+build])
/// - Plain version strings
pub fn compare_versions(current: &str, latest: &str) -> VersionCompare {
    if current == latest {
        return VersionCompare::Equal;
    }

    // Try parsing as RPM version
    if let Some(result) = compare_rpm_versions(current, latest) {
        return result;
    }

    // Try parsing as DEB version
    if let Some(result) = compare_deb_versions(current, latest) {
        return result;
    }

    // Try parsing as semver
    if let Some(result) = compare_semver(current, latest) {
        return result;
    }

    // Fallback: simple string comparison
    if latest > current {
        VersionCompare::Greater
    } else {
        VersionCompare::Lesser
    }
}

/// Compare RPM version strings
fn compare_rpm_versions(current: &str, latest: &str) -> Option<VersionCompare> {
    // RPM version format: [epoch:]version[-release]
    let parse_rpm = |s: &str| {
        let parts: Vec<&str> = s.splitn(2, ':').collect();
        let epoch = if parts.len() == 2 {
            parts[0].parse::<u64>().ok()
        } else {
            None
        };
        let version_release: Vec<&str> = if parts.len() == 2 { parts[1] } else { parts[0] }
            .splitn(2, '-')
            .collect();
        let version = version_release.first().copied().unwrap_or(s);
        let release = version_release.get(1).copied();
        (epoch, version.to_string(), release.map(|s| s.to_string()))
    };

    let (cur_epoch, cur_version, cur_release) = parse_rpm(current);
    let (lat_epoch, lat_version, lat_release) = parse_rpm(latest);

    // Compare epoch first
    if cur_epoch != lat_epoch {
        let cur_e = cur_epoch.unwrap_or(0);
        let lat_e = lat_epoch.unwrap_or(0);
        if lat_e > cur_e {
            return Some(VersionCompare::Greater);
        } else {
            return Some(VersionCompare::Lesser);
        }
    }

    // Compare version using dpkg comparison algorithm
    let version_cmp = compare_version_strings(cur_version.as_str(), lat_version.as_str());
    if version_cmp != 0 {
        return Some(if version_cmp > 0 {
            VersionCompare::Lesser
        } else {
            VersionCompare::Greater
        });
    }

    // Compare release
    let cur_rel = cur_release.as_deref().unwrap_or("");
    let lat_rel = lat_release.as_deref().unwrap_or("");
    let release_cmp = compare_version_strings(cur_rel, lat_rel);

    Some(if release_cmp > 0 {
        VersionCompare::Lesser
    } else if release_cmp < 0 {
        VersionCompare::Greater
    } else {
        // If still equal but strings differ, use latest > current
        if latest > current {
            VersionCompare::Greater
        } else {
            VersionCompare::Lesser
        }
    })
}

/// Compare DEB version strings using dpkg comparison algorithm
fn compare_deb_versions(current: &str, latest: &str) -> Option<VersionCompare> {
    // DEB version format: [epoch:]upstream_version[-debian_revision]
    let parse_deb = |s: &str| {
        let parts: Vec<&str> = s.splitn(2, ':').collect();
        let epoch = if parts.len() == 2 {
            parts[0].parse::<u64>().ok()
        } else {
            None
        };
        let version = if parts.len() == 2 { parts[1] } else { parts[0] };
        (epoch, version.to_string())
    };

    let (cur_epoch, cur_version) = parse_deb(current);
    let (lat_epoch, lat_version) = parse_deb(latest);

    // Compare epoch first
    if cur_epoch != lat_epoch {
        let cur_e = cur_epoch.unwrap_or(0);
        let lat_e = lat_epoch.unwrap_or(0);
        if lat_e > cur_e {
            return Some(VersionCompare::Greater);
        } else {
            return Some(VersionCompare::Lesser);
        }
    }

    // Compare using dpkg-style version comparison
    let cmp = compare_version_strings(cur_version.as_str(), lat_version.as_str());

    Some(if cmp > 0 {
        VersionCompare::Lesser
    } else if cmp < 0 || latest > current {
        VersionCompare::Greater
    } else {
        VersionCompare::Lesser
    })
}

/// Compare semantic versions
fn compare_semver(current: &str, latest: &str) -> Option<VersionCompare> {
    // Remove build metadata for comparison
    let clean = |s: &str| -> String { s.split('+').next().unwrap_or(s).to_string() };

    let cur_clean = clean(current);
    let lat_clean = clean(latest);

    // Parse major.minor.patch
    let parse_semver = |s: &str| -> Option<(u64, u64, u64, String)> {
        let parts: Vec<&str> = s.splitn(4, '.').collect();
        if parts.len() >= 3 {
            let major = parts[0].parse().ok()?;
            let minor = parts[1].parse().ok()?;
            let patch = parts[2].parse().ok()?;
            let prerelease = parts.get(3).map(|s| s.to_string()).unwrap_or_default();
            Some((major, minor, patch, prerelease))
        } else {
            None
        }
    };

    if let (Some(cur), Some(lat)) = (parse_semver(&cur_clean), parse_semver(&lat_clean)) {
        // Compare major.minor.patch
        if lat.0 != cur.0 {
            return Some(if lat.0 > cur.0 {
                VersionCompare::Greater
            } else {
                VersionCompare::Lesser
            });
        }
        if lat.1 != cur.1 {
            return Some(if lat.1 > cur.1 {
                VersionCompare::Greater
            } else {
                VersionCompare::Lesser
            });
        }
        if lat.2 != cur.2 {
            return Some(if lat.2 > cur.2 {
                VersionCompare::Greater
            } else {
                VersionCompare::Lesser
            });
        }

        // Pre-release comparison: pre-release < release
        let cur_has_pre = !cur.3.is_empty();
        let lat_has_pre = !lat.3.is_empty();

        if cur_has_pre && !lat_has_pre {
            return Some(VersionCompare::Lesser);
        } else if !cur_has_pre && lat_has_pre {
            return Some(VersionCompare::Greater);
        } else if cur_has_pre && lat_has_pre {
            // Compare pre-release strings
            let cmp = compare_version_strings(&cur.3, &lat.3);
            return Some(if cmp > 0 {
                VersionCompare::Lesser
            } else {
                VersionCompare::Greater
            });
        }

        return Some(VersionCompare::Equal);
    }

    None
}

/// Compare version strings using dpkg-style algorithm
/// Returns: 0 if equal, >0 if a > b, <0 if a < b
fn compare_version_strings(a: &str, b: &str) -> i32 {
    let a = a.trim();
    let b = b.trim();

    if a == b {
        return 0;
    }

    let mut a_iter = a.chars().peekable();
    let mut b_iter = b.chars().peekable();

    while let (Some(a_char), Some(b_char)) = (a_iter.peek(), b_iter.peek()) {
        if a_char.is_ascii_alphanumeric() && b_char.is_ascii_alphanumeric() {
            // Compare alphanumeric sequences
            let a_seq: String = a_iter
                .by_ref()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            let b_seq: String = b_iter
                .by_ref()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();

            // Try numeric comparison first
            if let (Ok(a_num), Ok(b_num)) = (a_seq.parse::<u64>(), b_seq.parse::<u64>()) {
                if a_num != b_num {
                    return a_num.cmp(&b_num) as i32;
                }
            } else {
                // Lexicographic comparison
                match a_seq.cmp(&b_seq) {
                    std::cmp::Ordering::Greater => return 1,
                    std::cmp::Ordering::Less => return -1,
                    _ => {}
                }
            }
        } else if *a_char == *b_char {
            a_iter.next();
            b_iter.next();
        } else {
            // Handle special characters: ~ < < = > ~
            // In dpkg: ~ sorts before nothing
            let a_special = *a_char == '~';
            let b_special = *b_char == '~';

            if a_special && !b_special {
                return -1;
            } else if !a_special && b_special {
                return 1;
            } else {
                return a_char.cmp(b_char) as i32;
            }
        }
    }

    // Handle remaining characters
    0
}

impl std::fmt::Display for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Action::Install => write!(f, "install"),
            Action::Remove => write!(f, "remove"),
            Action::InstallSys => write!(f, "install-sys"),
            Action::Purge => write!(f, "purge"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_history_operations() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");

        let mut history = History::new(&db_path)?;
        history.init()?;

        // Record an install operation
        let id = history.record_install("vim")?;
        assert!(id > 0);

        // Record a remove operation
        let _ = history.record_remove("vim")?;

        // List operations
        let ops = history.list(Some(10))?;
        assert_eq!(ops.len(), 2);

        // Get specific operation
        let op = history.get(id)?;
        assert_eq!(op.package, "vim");

        // Undo operation
        let undo_op = history.undo(id)?;
        assert_eq!(undo_op.package, "vim");

        Ok(())
    }

    #[test]
    fn test_history_count_and_clear() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");

        let history = History::new(&db_path)?;
        history.init()?;

        assert_eq!(history.count()?, 0);

        history.record_install("vim")?;
        history.record_remove("vim")?;

        assert_eq!(history.count()?, 2);

        history.clear()?;
        assert_eq!(history.count()?, 0);
        assert!(history.list(None)?.is_empty());

        Ok(())
    }

    #[test]
    fn test_history_package_history_and_output() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");

        let history = History::new(&db_path)?;
        history.init()?;

        let id = history.record(Action::Install, "vim", false, Some("dependency error"))?;
        history.record(Action::Remove, "vim", true, None)?;
        history.record_install("curl")?;

        let op = history.get(id)?;
        assert!(!op.success);
        assert_eq!(op.output.as_deref(), Some("dependency error"));

        let vim_ops = history.get_package_history("vim")?;
        assert_eq!(vim_ops.len(), 2);
        assert_eq!(vim_ops[0].package, "vim");
        assert_eq!(vim_ops[1].package, "vim");

        Ok(())
    }

    #[test]
    fn test_package_info_round_trip() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");

        let history = History::new(&db_path)?;

        // Create the installed_packages table (normally done by SchemaManager)
        history.db.execute(
            "CREATE TABLE IF NOT EXISTS installed_packages (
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
        slot TEXT NOT NULL DEFAULT 'default'
        )",
            [],
        )?;

        // Record a package
        let id = history.record_package(
            "test-repo", // repo_name
            "vscode",
            "1.95.0",
            "user",
            Some("/opt/ii/apps/vscode"),
            Some("/usr/local/bin/code"),
            Some("/usr/local/share/applications/code.desktop"),
        )?;
        assert!(id > 0);

        // Get the package
        let pkg = history.get_package("vscode")?.unwrap();
        assert_eq!(pkg.name, "vscode");
        assert_eq!(pkg.version, "1.95.0");
        assert_eq!(pkg.repo_name, "test-repo");
        assert_eq!(pkg.install_mode, "user");
        assert_eq!(pkg.install_dir.as_deref(), Some("/opt/ii/apps/vscode"));
        assert!(!pkg.has_update());

        // Update latest available
        history.update_package_latest("vscode", "1.96.0")?;
        let pkg = history.get_package("vscode")?.unwrap();
        assert_eq!(pkg.latest_available.as_deref(), Some("1.96.0"));
        assert!(pkg.has_update());

        // Update version
        history.update_package_version("vscode", "1.96.0")?;
        let pkg = history.get_package("vscode")?.unwrap();
        assert_eq!(pkg.version, "1.96.0");
        assert!(!pkg.has_update());

        // List packages
        let packages = history.list_packages()?;
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].name, "vscode");

        // Remove package
        history.remove_package("vscode")?;
        assert!(history.get_package("vscode")?.is_none());

        Ok(())
    }

    #[test]
    fn test_package_info_multiple_repos() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");

        let history = History::new(&db_path)?;

        // Create the installed_packages table
        history.db.execute(
            "CREATE TABLE IF NOT EXISTS installed_packages (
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
        slot TEXT NOT NULL DEFAULT 'default'
        )",
            [],
        )?;

        // Record packages from different repositories
        history.record_package(
            "repo1", // repo 1
            "app1",
            "1.0.0",
            "user",
            Some("/opt/app1"),
            None,
            None,
        )?;

        history.record_package(
            "repo2", // repo 2
            "app2",
            "2.0.0",
            "system",
            Some("/opt/app2"),
            None,
            None,
        )?;

        // List all packages
        let packages = history.list_packages()?;
        assert_eq!(packages.len(), 2);

        // Verify each package has correct repo_name
        let app1 = history.get_package("app1")?.unwrap();
        assert_eq!(app1.repo_name, "repo1");
        assert_eq!(app1.install_mode, "user");

        let app2 = history.get_package("app2")?.unwrap();
        assert_eq!(app2.repo_name, "repo2");
        assert_eq!(app2.install_mode, "system");

        Ok(())
    }
}

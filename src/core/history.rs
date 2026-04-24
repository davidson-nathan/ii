use chrono::{DateTime, Utc};
use rusqlite::{types::Type, types::Value as SqlValue, Connection, Row};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::str::FromStr;

use crate::core::errors::IiError;
use crate::core::source::PackageSource;
use crate::core::DbResultExt;

const DEFAULT_SLOT: &str = "default";
const OPERATION_COLUMNS: &str =
    "id, action, package, source, slot, version, details, timestamp, success, output, undone, undone_at, undone_by_id, command";

/// Action types for history tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Install,
    Remove,
    InstallSys,
    InstallCross,
    InstallGit,
    InstallAppImage,
    InstallFlatpak,
    Update,
    Purge,
}

impl Action {
    /// Convert action to a string representation for database storage.
    pub fn as_str(&self) -> &'static str {
        match self {
            Action::Install => "install",
            Action::Remove => "remove",
            Action::InstallSys => "install-sys",
            Action::InstallCross => "install-cross",
            Action::InstallGit => "install-git",
            Action::InstallAppImage => "install-appimage",
            Action::InstallFlatpak => "install-flatpak",
            Action::Update => "update",
            Action::Purge => "purge",
        }
    }

    /// Get the reverse action for undo planning.
    pub fn reverse(self) -> Result<Self, IiError> {
        match self {
            Action::Install
            | Action::InstallSys
            | Action::InstallCross
            | Action::InstallGit
            | Action::InstallAppImage
            | Action::InstallFlatpak => Ok(Action::Remove),
            Action::Remove | Action::Purge => Ok(Action::Install),
            Action::Update => Ok(Action::Update),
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
            "install-cross" | "installcross" => Ok(Action::InstallCross),
            "install-git" | "installgit" => Ok(Action::InstallGit),
            "install-appimage" | "installappimage" => Ok(Action::InstallAppImage),
            "install-flatpak" | "installflatpak" => Ok(Action::InstallFlatpak),
            "update" => Ok(Action::Update),
            "purge" => Ok(Action::Purge),
            _ => Err(format!("Unknown action: {}", s)),
        }
    }
}

impl std::fmt::Display for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Source-specific operation details persisted as JSON.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum OperationDetails {
    Native(NativeDetails),
    CrossDeb(CrossDebDetails),
    CrossRpm(CrossRpmDetails),
    CrossZst(CrossZstDetails),
    Tar(TarDetails),
    Git(GitDetails),
    AppImage(AppImageDetails),
    Flatpak(FlatpakDetails),
}

impl OperationDetails {
    pub fn native(repository: impl Into<String>) -> Self {
        Self::Native(NativeDetails {
            repository: repository.into(),
        })
    }

    pub fn cross_deb(
        url: impl Into<String>,
        install_dir: Option<String>,
        launcher_path: Option<String>,
        desktop_entry_path: Option<String>,
        file_manifest: Vec<String>,
    ) -> Self {
        Self::CrossDeb(CrossDebDetails {
            url: url.into(),
            install_dir,
            launcher_path,
            desktop_entry_path,
            file_manifest,
        })
    }

    pub fn cross_rpm(
        url: impl Into<String>,
        install_dir: Option<String>,
        launcher_path: Option<String>,
        desktop_entry_path: Option<String>,
        file_manifest: Vec<String>,
    ) -> Self {
        Self::CrossRpm(CrossRpmDetails {
            url: url.into(),
            install_dir,
            launcher_path,
            desktop_entry_path,
            file_manifest,
        })
    }

    pub fn cross_zst(
        url: impl Into<String>,
        install_dir: Option<String>,
        launcher_path: Option<String>,
        desktop_entry_path: Option<String>,
        file_manifest: Vec<String>,
    ) -> Self {
        Self::CrossZst(CrossZstDetails {
            url: url.into(),
            install_dir,
            launcher_path,
            desktop_entry_path,
            file_manifest,
        })
    }

    pub fn tar(
        url: impl Into<String>,
        install_dir: Option<String>,
        launcher_path: Option<String>,
        desktop_entry_path: Option<String>,
        extracted_files: Vec<String>,
    ) -> Self {
        Self::Tar(TarDetails {
            url: url.into(),
            install_dir,
            launcher_path,
            desktop_entry_path,
            extracted_files,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn git(
        url: impl Into<String>,
        format: Option<String>,
        arch: Option<String>,
        libc: Option<String>,
        slot: Option<String>,
        binary_name: Option<String>,
        launcher_path: Option<String>,
        desktop_entry_path: Option<String>,
        asset_name: Option<String>,
    ) -> Self {
        Self::Git(GitDetails {
            url: url.into(),
            format,
            arch,
            libc,
            slot,
            binary_name,
            launcher_path,
            desktop_entry_path,
            asset_name,
        })
    }

    pub fn appimage(
        url: impl Into<String>,
        binary_path: Option<String>,
        launcher_path: Option<String>,
        desktop_entry_path: Option<String>,
    ) -> Self {
        Self::AppImage(AppImageDetails {
            url: url.into(),
            binary_path,
            launcher_path,
            desktop_entry_path,
        })
    }

    pub fn flatpak(remote: impl Into<String>, branch: impl Into<String>) -> Self {
        Self::Flatpak(FlatpakDetails {
            remote: remote.into(),
            branch: branch.into(),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NativeDetails {
    pub repository: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CrossDebDetails {
    pub url: String,
    pub install_dir: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
    pub file_manifest: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CrossRpmDetails {
    pub url: String,
    pub install_dir: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
    pub file_manifest: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CrossZstDetails {
    pub url: String,
    pub install_dir: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
    pub file_manifest: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TarDetails {
    pub url: String,
    pub install_dir: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
    pub extracted_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GitDetails {
    pub url: String,
    pub format: Option<String>,
    pub arch: Option<String>,
    pub libc: Option<String>,
    pub slot: Option<String>,
    pub binary_name: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
    #[serde(default)]
    pub asset_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppImageDetails {
    pub url: String,
    pub binary_path: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FlatpakDetails {
    pub remote: String,
    pub branch: String,
}

/// Metadata associated with a history operation.
#[derive(Debug, Clone, PartialEq)]
pub struct OperationMeta {
    pub source: PackageSource,
    pub slot: String,
    pub version: Option<String>,
    pub details: Option<OperationDetails>,
    pub output: Option<String>,
    pub command: Option<String>,
}

impl Default for OperationMeta {
    fn default() -> Self {
        Self {
            source: PackageSource::Native,
            slot: DEFAULT_SLOT.to_string(),
            version: None,
            details: None,
            output: None,
            command: None,
        }
    }
}

/// Builder for operation metadata.
#[derive(Debug, Clone)]
pub struct OperationMetaBuilder {
    meta: OperationMeta,
}

impl OperationMetaBuilder {
    pub fn new(source: PackageSource) -> Self {
        Self {
            meta: OperationMeta {
                source,
                ..OperationMeta::default()
            },
        }
    }

    pub fn slot(mut self, slot: impl Into<String>) -> Self {
        self.meta.slot = slot.into();
        self
    }

    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.meta.version = Some(version.into());
        self
    }

    pub fn details(mut self, details: OperationDetails) -> Self {
        self.meta.details = Some(details);
        self
    }

    pub fn output(mut self, output: impl Into<String>) -> Self {
        self.meta.output = Some(output.into());
        self
    }

    pub fn command(mut self, command: impl Into<String>) -> Self {
        self.meta.command = Some(command.into());
        self
    }

    pub fn build(self) -> OperationMeta {
        self.meta
    }
}

/// History entry structure.
#[derive(Debug, Clone)]
pub struct Operation {
    pub id: i64,
    pub action: Action,
    pub package: String,
    pub source: PackageSource,
    pub slot: String,
    pub version: Option<String>,
    pub details: Option<OperationDetails>,
    pub timestamp: DateTime<Utc>,
    pub success: bool,
    pub output: Option<String>,
    pub undone: bool,
    pub undone_at: Option<DateTime<Utc>>,
    pub undone_by_id: Option<i64>,
    pub command: Option<String>,
}

/// Package information from installed_packages table.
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
    /// Check if an update is available.
    pub fn has_update(&self) -> bool {
        match &self.latest_available {
            Some(latest) => latest != &self.version,
            None => false,
        }
    }
}

/// History manager for SQLite operations.
#[derive(Debug)]
pub struct History {
    pub db: Connection,
}

impl History {
    /// Create a new History instance.
    pub fn new(db_path: &Path) -> Result<Self, IiError> {
        let db = Connection::open(db_path).to_db_result()?;
        Ok(Self { db })
    }

    /// Initialize the database schema for operations.
    pub fn init(&self) -> Result<(), IiError> {
        self.db
            .execute(
                "CREATE TABLE IF NOT EXISTS operations (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    action TEXT NOT NULL,
                    package TEXT NOT NULL,
                    source TEXT NOT NULL DEFAULT 'native',
                    slot TEXT DEFAULT 'default',
                    version TEXT,
                    details TEXT,
                    timestamp TEXT NOT NULL,
                  success INTEGER NOT NULL,
                  output TEXT,
                  undone INTEGER DEFAULT 0,
                  undone_at TEXT,
                  undone_by_id INTEGER,
                  command TEXT,
                  FOREIGN KEY (undone_by_id) REFERENCES operations(id)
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

        self.db
            .execute(
                "CREATE INDEX IF NOT EXISTS idx_operations_undone ON operations(undone)",
                [],
            )
            .to_db_result()?;

        self.db
            .execute(
                "CREATE INDEX IF NOT EXISTS idx_operations_source ON operations(source)",
                [],
            )
            .to_db_result()?;

        Ok(())
    }

    /// Record an operation with default native metadata.
    pub fn record(
        &self,
        action: Action,
        package: &str,
        success: bool,
        output: Option<&str>,
    ) -> Result<i64, IiError> {
        let mut builder = OperationMetaBuilder::new(PackageSource::Native).slot(DEFAULT_SLOT);
        if let Some(msg) = output {
            builder = builder.output(msg.to_string());
        }

        self.record_with_meta(action, package, success, builder.build())
    }

    /// Record an operation with explicit metadata.
    pub fn record_with_meta(
        &self,
        action: Action,
        package: &str,
        success: bool,
        meta: OperationMeta,
    ) -> Result<i64, IiError> {
        let timestamp = Utc::now().to_rfc3339();
        let details_json = match meta.details {
            Some(details) => Some(serde_json::to_string(&details)?),
            None => None,
        };

        // Capture the command if not already set in meta
        let command = meta
            .command
            .unwrap_or_else(|| std::env::args().collect::<Vec<_>>().join(" "));

        self.db
            .execute(
                "INSERT INTO operations (action, package, source, slot, version, details, timestamp, success, output, undone, undone_at, undone_by_id, command)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 0, NULL, NULL, ?)",
                rusqlite::params![
                    action.as_str(),
                    package,
                    source_to_db(&meta.source),
                    if meta.slot.is_empty() { DEFAULT_SLOT } else { meta.slot.as_str() },
                    meta.version,
                    details_json,
                    timestamp,
                    if success { 1 } else { 0 },
                    meta.output,
                    command,
                ],
            )
            .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Record an install operation for native packages.
    pub fn record_install(&self, package: &str) -> Result<i64, IiError> {
        self.record(Action::Install, package, true, None)
    }

    pub fn record_install_native(
        &self,
        package: &str,
        version: Option<&str>,
        repository: Option<&str>,
    ) -> Result<i64, IiError> {
        let mut builder = OperationMetaBuilder::new(PackageSource::Native).slot(DEFAULT_SLOT);
        if let Some(v) = version {
            builder = builder.version(v.to_string());
        }
        if let Some(repo) = repository {
            builder = builder.details(OperationDetails::native(repo.to_string()));
        }

        self.record_with_meta(Action::Install, package, true, builder.build())
    }

    pub fn record_install_cross(
        &self,
        action: Action,
        package: &str,
        source: PackageSource,
        slot: Option<&str>,
        version: Option<&str>,
        details: Option<OperationDetails>,
    ) -> Result<i64, IiError> {
        let mut builder = OperationMetaBuilder::new(source).slot(slot.unwrap_or(DEFAULT_SLOT));
        if let Some(v) = version {
            builder = builder.version(v.to_string());
        }
        if let Some(d) = details {
            builder = builder.details(d);
        }

        self.record_with_meta(action, package, true, builder.build())
    }

    pub fn record_install_git(
        &self,
        package: &str,
        slot: Option<&str>,
        version: Option<&str>,
        details: Option<OperationDetails>,
    ) -> Result<i64, IiError> {
        self.record_install_cross(
            Action::InstallGit,
            package,
            PackageSource::GitHub,
            slot,
            version,
            details,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_git_package_metadata(
        &self,
        name: &str,
        source_type: &str,
        repository_url: &str,
        version: &str,
        commit_hash: Option<&str>,
        install_path: &str,
        binary_path: &str,
        desktop_entry_path: Option<&str>,
        checksum: Option<&str>,
        is_self: bool,
        asset_name: Option<&str>,
        asset_format: Option<&str>,
        slot: &str,
    ) -> Result<(), IiError> {
        let normalized_slot = if slot.trim().is_empty() {
            DEFAULT_SLOT
        } else {
            slot
        };
        // Legacy databases may define git_packages.checksum as NOT NULL.
        // Use empty string when checksum is unavailable for compatibility.
        let checksum_value = checksum.unwrap_or("");
        let mut attempted_schema_migration = false;
        loop {
            match self.upsert_git_package_metadata_once(
                name,
                source_type,
                repository_url,
                version,
                commit_hash,
                install_path,
                binary_path,
                desktop_entry_path,
                checksum_value,
                is_self,
                asset_name,
                asset_format,
                normalized_slot,
            ) {
                Ok(()) => return Ok(()),
                Err(e)
                    if !attempted_schema_migration
                        && Self::is_legacy_git_packages_slot_schema_error(&e) =>
                {
                    tracing::warn!(
                        "Detected legacy git_packages schema (slot-incompatible), migrating table"
                    );
                    self.migrate_git_packages_schema_for_slots()?;
                    attempted_schema_migration = true;
                }
                Err(e) => return Err(IiError::DatabaseError(e)),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn upsert_git_package_metadata_once(
        &self,
        name: &str,
        source_type: &str,
        repository_url: &str,
        version: &str,
        commit_hash: Option<&str>,
        install_path: &str,
        binary_path: &str,
        desktop_entry_path: Option<&str>,
        checksum_value: &str,
        is_self: bool,
        asset_name: Option<&str>,
        asset_format: Option<&str>,
        slot: &str,
    ) -> std::result::Result<(), rusqlite::Error> {
        // Compatibility upsert: UPDATE first, then INSERT if no rows were updated.
        // This avoids relying on ON CONFLICT targets that older databases may not have.
        let updated = self.db.execute(
            "UPDATE git_packages
             SET repository_url = ?,
                 version = ?,
                 commit_hash = ?,
                 install_path = ?,
                 binary_path = ?,
                 desktop_entry_path = ?,
                 checksum = ?,
                 is_self = ?,
                 asset_name = ?,
                 asset_format = ?
             WHERE name = ? AND source_type = ? AND slot = ?",
            rusqlite::params![
                repository_url,
                version,
                commit_hash,
                install_path,
                binary_path,
                desktop_entry_path,
                checksum_value,
                if is_self { 1 } else { 0 },
                asset_name,
                asset_format,
                name,
                source_type,
                slot
            ],
        )?;

        if updated == 0 {
            self.db.execute(
                "INSERT INTO git_packages (
                    name, source_type, repository_url, version, commit_hash,
                    install_path, binary_path, desktop_entry_path, checksum,
                    is_self, asset_name, asset_format, slot
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                rusqlite::params![
                    name,
                    source_type,
                    repository_url,
                    version,
                    commit_hash,
                    install_path,
                    binary_path,
                    desktop_entry_path,
                    checksum_value,
                    if is_self { 1 } else { 0 },
                    asset_name,
                    asset_format,
                    slot
                ],
            )?;
        }

        Ok(())
    }

    fn is_legacy_git_packages_slot_schema_error(err: &rusqlite::Error) -> bool {
        match err {
            rusqlite::Error::SqliteFailure(_, Some(msg)) => {
                msg.contains(
                    "UNIQUE constraint failed: git_packages.name, git_packages.source_type",
                ) || msg.contains("no such column: slot")
            }
            _ => false,
        }
    }

    fn migrate_git_packages_schema_for_slots(&self) -> Result<(), IiError> {
        let mut stmt = self
            .db
            .prepare("PRAGMA table_info(git_packages)")
            .to_db_result()?;
        let columns = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .to_db_result()?
            .collect::<std::result::Result<Vec<_>, _>>()
            .to_db_result()?;

        if columns.is_empty() {
            return Ok(());
        }

        let has_column = |name: &str| columns.iter().any(|col| col == name);
        let column_expr = |name: &str, fallback: &str| -> String {
            if has_column(name) {
                name.to_string()
            } else {
                format!("{} AS {}", fallback, name)
            }
        };

        let checksum_expr = if has_column("checksum") {
            "COALESCE(checksum, '') AS checksum".to_string()
        } else {
            "'' AS checksum".to_string()
        };
        let installed_at_expr = if has_column("installed_at") {
            "COALESCE(installed_at, CURRENT_TIMESTAMP) AS installed_at".to_string()
        } else {
            "CURRENT_TIMESTAMP AS installed_at".to_string()
        };
        let is_self_expr = if has_column("is_self") {
            "COALESCE(is_self, 0) AS is_self".to_string()
        } else {
            "0 AS is_self".to_string()
        };
        let slot_expr = if has_column("slot") {
            "COALESCE(NULLIF(slot, ''), 'default') AS slot".to_string()
        } else {
            "'default' AS slot".to_string()
        };

        let select_sql = vec![
            column_expr("id", "NULL"),
            column_expr("name", "''"),
            column_expr("source_type", "''"),
            column_expr("repository_url", "''"),
            column_expr("version", "''"),
            column_expr("commit_hash", "NULL"),
            column_expr("install_path", "''"),
            column_expr("binary_path", "''"),
            column_expr("desktop_entry_path", "NULL"),
            checksum_expr,
            installed_at_expr,
            is_self_expr,
            column_expr("asset_name", "NULL"),
            column_expr("asset_format", "NULL"),
            slot_expr,
        ]
        .join(", ");

        self.db
            .execute_batch("BEGIN IMMEDIATE TRANSACTION;")
            .to_db_result()?;

        let migration_result: std::result::Result<(), rusqlite::Error> = (|| {
            self.db
                .execute("DROP TABLE IF EXISTS git_packages_migrated", [])?;
            self.db.execute(
                "CREATE TABLE git_packages_migrated (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL,
                    source_type TEXT NOT NULL,
                    repository_url TEXT NOT NULL,
                    version TEXT NOT NULL,
                    commit_hash TEXT,
                    install_path TEXT NOT NULL,
                    binary_path TEXT NOT NULL,
                    desktop_entry_path TEXT,
                    checksum TEXT,
                    installed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                    is_self INTEGER DEFAULT 0,
                    asset_name TEXT,
                    asset_format TEXT,
                    slot TEXT NOT NULL DEFAULT 'default',
                    UNIQUE(name, source_type, slot)
                )",
                [],
            )?;

            let copy_sql = format!(
                "INSERT INTO git_packages_migrated (
                    id, name, source_type, repository_url, version, commit_hash,
                    install_path, binary_path, desktop_entry_path, checksum,
                    installed_at, is_self, asset_name, asset_format, slot
                 )
                 SELECT {}
                 FROM git_packages",
                select_sql
            );
            self.db.execute(&copy_sql, [])?;
            self.db.execute("DROP TABLE git_packages", [])?;
            self.db.execute(
                "ALTER TABLE git_packages_migrated RENAME TO git_packages",
                [],
            )?;
            self.db.execute(
                "CREATE INDEX IF NOT EXISTS idx_git_packages_name ON git_packages(name)",
                [],
            )?;
            self.db.execute(
                "CREATE INDEX IF NOT EXISTS idx_git_packages_source ON git_packages(source_type)",
                [],
            )?;
            self.db.execute(
                "CREATE INDEX IF NOT EXISTS idx_git_packages_self ON git_packages(is_self)",
                [],
            )?;
            self.db.execute(
                "CREATE INDEX IF NOT EXISTS idx_git_packages_slot ON git_packages(slot)",
                [],
            )?;
            Ok(())
        })();

        match migration_result {
            Ok(()) => {
                self.db.execute_batch("COMMIT;").to_db_result()?;
                Ok(())
            }
            Err(e) => {
                let _ = self.db.execute_batch("ROLLBACK;");
                Err(IiError::DatabaseError(e))
            }
        }
    }

    pub fn record_install_appimage(
        &self,
        package: &str,
        slot: Option<&str>,
        version: Option<&str>,
        details: Option<OperationDetails>,
    ) -> Result<i64, IiError> {
        self.record_install_cross(
            Action::InstallAppImage,
            package,
            PackageSource::AppImage,
            slot,
            version,
            details,
        )
    }

    pub fn record_install_flatpak(
        &self,
        package: &str,
        version: Option<&str>,
        details: Option<OperationDetails>,
    ) -> Result<i64, IiError> {
        self.record_install_cross(
            Action::InstallFlatpak,
            package,
            PackageSource::Flatpak,
            Some(DEFAULT_SLOT),
            version,
            details,
        )
    }

    /// Record a remove operation with default native metadata.
    pub fn record_remove(&self, package: &str) -> Result<i64, IiError> {
        self.record(Action::Remove, package, true, None)
    }

    pub fn record_remove_with_context(
        &self,
        package: &str,
        source: PackageSource,
        slot: Option<&str>,
        version: Option<&str>,
        details: Option<OperationDetails>,
    ) -> Result<i64, IiError> {
        let mut builder = OperationMetaBuilder::new(source).slot(slot.unwrap_or(DEFAULT_SLOT));
        if let Some(v) = version {
            builder = builder.version(v.to_string());
        }
        if let Some(d) = details {
            builder = builder.details(d);
        }

        self.record_with_meta(Action::Remove, package, true, builder.build())
    }

    pub fn record_purge(&self, package: &str) -> Result<i64, IiError> {
        self.record(Action::Purge, package, true, None)
    }

    pub fn record_update(&self, package: &str, output: Option<&str>) -> Result<i64, IiError> {
        self.record(Action::Update, package, true, output)
    }

    /// Record remove operation by discovering package context from installed_packages.
    pub fn record_remove_for_installed(
        &self,
        package: &str,
        slot: Option<&str>,
    ) -> Result<i64, IiError> {
        let slot_name = slot.unwrap_or(DEFAULT_SLOT);

        let context = self
            .db
            .query_row(
                "SELECT source, slot, version FROM installed_packages WHERE name = ? AND slot = ? LIMIT 1",
                rusqlite::params![package, slot_name],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            );

        match context {
            Ok((source_str, slot_value, version)) => {
                let source = source_str.parse::<PackageSource>().map_err(|e| {
                    IiError::InvalidOperation(format!(
                        "Invalid package source '{}': {}",
                        source_str, e
                    ))
                })?;
                let details = self.latest_install_details(package, &slot_value)?;
                self.record_remove_with_context(
                    package,
                    source,
                    Some(&slot_value),
                    version.as_deref(),
                    details,
                )
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => self.record_remove(package),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// List operations with optional limit.
    pub fn list(&self, limit: Option<usize>) -> Result<Vec<Operation>, IiError> {
        let limit = limit.unwrap_or(50) as i64;

        let mut stmt = self
            .db
            .prepare(&format!(
                "SELECT {} FROM operations ORDER BY id DESC LIMIT ?",
                OPERATION_COLUMNS
            ))
            .to_db_result()?;

        let rows = stmt
            .query_map([limit], parse_operation_row)
            .to_db_result()?;

        let mut operations = Vec::new();
        for op in rows {
            operations.push(op.to_db_result()?);
        }

        Ok(operations)
    }

    /// List operations with optional filters.
    pub fn list_filtered(
        &self,
        limit: Option<usize>,
        package: Option<&str>,
        action: Option<Action>,
        source: Option<PackageSource>,
    ) -> Result<Vec<Operation>, IiError> {
        let mut query = format!("SELECT {} FROM operations", OPERATION_COLUMNS);
        let mut where_clauses = Vec::new();
        let mut params = Vec::new();

        if let Some(pkg) = package {
            where_clauses.push("package = ?".to_string());
            params.push(SqlValue::Text(pkg.to_string()));
        }

        if let Some(action_value) = action {
            where_clauses.push("action = ?".to_string());
            params.push(SqlValue::Text(action_value.as_str().to_string()));
        }

        if let Some(source_value) = source {
            where_clauses.push("source = ?".to_string());
            params.push(SqlValue::Text(source_to_db(&source_value).to_string()));
        }

        if !where_clauses.is_empty() {
            query.push_str(" WHERE ");
            query.push_str(&where_clauses.join(" AND "));
        }

        query.push_str(" ORDER BY id DESC LIMIT ?");
        params.push(SqlValue::Integer(limit.unwrap_or(50) as i64));

        let mut stmt = self.db.prepare(&query).to_db_result()?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(params), parse_operation_row)
            .to_db_result()?;

        let mut operations = Vec::new();
        for op in rows {
            operations.push(op.to_db_result()?);
        }

        Ok(operations)
    }

    /// Get a specific operation by ID.
    pub fn get(&self, id: i64) -> Result<Operation, IiError> {
        let mut stmt = self
            .db
            .prepare(&format!(
                "SELECT {} FROM operations WHERE id = ?",
                OPERATION_COLUMNS
            ))
            .to_db_result()?;

        stmt.query_row([id], parse_operation_row)
            .map_err(IiError::DatabaseError)
    }

    /// Get operations for a specific package.
    pub fn get_package_history(&self, package: &str) -> Result<Vec<Operation>, IiError> {
        let mut stmt = self
            .db
            .prepare(&format!(
                "SELECT {} FROM operations WHERE package = ? ORDER BY id DESC",
                OPERATION_COLUMNS
            ))
            .to_db_result()?;

        let rows = stmt
            .query_map([package], parse_operation_row)
            .to_db_result()?;

        let mut operations = Vec::new();
        for op in rows {
            operations.push(op.to_db_result()?);
        }

        Ok(operations)
    }

    /// Get count of operations.
    pub fn count(&self) -> Result<i64, IiError> {
        self.db
            .query_row("SELECT COUNT(*) FROM operations", [], |row| row.get(0))
            .map_err(IiError::DatabaseError)
    }

    /// Clear all operations.
    pub fn clear(&self) -> Result<(), IiError> {
        self.db
            .execute("DELETE FROM operations", [])
            .to_db_result()?;
        Ok(())
    }

    /// Get the last undoable operation.
    pub fn get_last_undoable(&self) -> Result<Option<Operation>, IiError> {
        let mut stmt = self
            .db
            .prepare(&format!(
                "SELECT {} FROM operations WHERE success = 1 AND undone = 0 ORDER BY id DESC LIMIT 1",
                OPERATION_COLUMNS
            ))
            .to_db_result()?;

        match stmt.query_row([], parse_operation_row) {
            Ok(op) => Ok(Some(op)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Get the last operation currently in undone state.
    pub fn get_last_undone(&self) -> Result<Option<Operation>, IiError> {
        let mut stmt = self
            .db
            .prepare(&format!(
                "SELECT {} FROM operations WHERE success = 1 AND undone = 1 ORDER BY id DESC LIMIT 1",
                OPERATION_COLUMNS
            ))
            .to_db_result()?;

        match stmt.query_row([], parse_operation_row) {
            Ok(op) => Ok(Some(op)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Resolve and validate an operation for undo.
    pub fn get_undo_operation(&self, id: Option<i64>) -> Result<Operation, IiError> {
        let operation = match id {
            Some(operation_id) => self.get(operation_id)?,
            None => self.get_last_undoable()?.ok_or_else(|| {
                IiError::InvalidOperation("No operation available to undo".to_string())
            })?,
        };

        if !operation.success {
            return Err(IiError::InvalidOperation(format!(
                "Operation {} failed and cannot be undone",
                operation.id
            )));
        }

        if operation.undone {
            return Err(IiError::InvalidOperation(format!(
                "Operation {} is already undone",
                operation.id
            )));
        }

        Ok(operation)
    }

    /// Resolve and validate an operation for redo.
    pub fn get_redo_operation(&self, id: Option<i64>) -> Result<Operation, IiError> {
        let operation = match id {
            Some(operation_id) => self.get(operation_id)?,
            None => self.get_last_undone()?.ok_or_else(|| {
                IiError::InvalidOperation("No operation available to redo".to_string())
            })?,
        };

        if !operation.success {
            return Err(IiError::InvalidOperation(format!(
                "Operation {} failed and cannot be redone",
                operation.id
            )));
        }

        if !operation.undone {
            return Err(IiError::InvalidOperation(format!(
                "Operation {} was not undone and cannot be redone",
                operation.id
            )));
        }

        Ok(operation)
    }

    /// Mark an operation as undone.
    pub fn mark_undone(&self, id: i64, undone_by_id: i64) -> Result<(), IiError> {
        let now = Utc::now().to_rfc3339();
        self.db
            .execute(
                "UPDATE operations SET undone = 1, undone_at = ?, undone_by_id = ? WHERE id = ?",
                rusqlite::params![now, undone_by_id, id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Mark an operation as active again after redo.
    pub fn mark_redone(&self, id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE operations SET undone = 0, undone_at = NULL, undone_by_id = NULL WHERE id = ?",
                [id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Record undo bookkeeping for a successfully executed undo.
    pub fn record_undo(&self, operation: &Operation) -> Result<i64, IiError> {
        let undo_action = operation.action.reverse()?;

        let mut builder =
            OperationMetaBuilder::new(operation.source.clone()).slot(operation.slot.clone());
        if let Some(version) = &operation.version {
            builder = builder.version(version.clone());
        }
        if let Some(details) = &operation.details {
            builder = builder.details(details.clone());
        }
        builder = builder.output(format!("undo of operation {}", operation.id));

        let undo_id =
            self.record_with_meta(undo_action, &operation.package, true, builder.build())?;
        self.mark_undone(operation.id, undo_id)?;
        Ok(undo_id)
    }

    /// Record redo bookkeeping for a successfully executed redo.
    pub fn record_redo(&self, operation: &Operation) -> Result<i64, IiError> {
        let mut builder =
            OperationMetaBuilder::new(operation.source.clone()).slot(operation.slot.clone());
        if let Some(version) = &operation.version {
            builder = builder.version(version.clone());
        }
        if let Some(details) = &operation.details {
            builder = builder.details(details.clone());
        }
        builder = builder.output(format!("redo of operation {}", operation.id));

        let redo_id =
            self.record_with_meta(operation.action, &operation.package, true, builder.build())?;
        self.mark_redone(operation.id)?;
        Ok(redo_id)
    }

    /// Backward-compatible undo helper.
    pub fn undo(&mut self, id: i64) -> Result<Operation, IiError> {
        let operation = self.get_undo_operation(Some(id))?;
        self.record_undo(&operation)?;
        Ok(operation)
    }

    /// Redo helper.
    pub fn redo(&mut self, id: Option<i64>) -> Result<Operation, IiError> {
        let operation = self.get_redo_operation(id)?;
        self.record_redo(&operation)?;
        Ok(operation)
    }

    fn latest_install_details(
        &self,
        package: &str,
        slot: &str,
    ) -> Result<Option<OperationDetails>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT details
                 FROM operations
                 WHERE package = ?
                   AND slot = ?
                   AND success = 1
                   AND action IN ('install', 'install-sys', 'install-cross', 'install-git', 'install-appimage', 'install-flatpak')
                 ORDER BY id DESC
                 LIMIT 1",
            )
            .to_db_result()?;

        let details_json = match stmt.query_row(rusqlite::params![package, slot], |row| {
            row.get::<_, Option<String>>(0)
        }) {
            Ok(value) => value,
            Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
            Err(e) => return Err(IiError::DatabaseError(e)),
        };

        match details_json {
            Some(raw) => Ok(Some(serde_json::from_str(&raw)?)),
            None => Ok(None),
        }
    }

    /// Record an installed package with repo_name FK.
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
        source: &str,
        slot: &str,
    ) -> Result<i64, IiError> {
        let install_date = Utc::now().to_rfc3339();
        let repo_name = if repo_name.trim().is_empty() {
            None
        } else {
            Some(repo_name)
        };

        let mut stmt = self.db.prepare(
        "INSERT OR REPLACE INTO installed_packages (name, version, repo_name, install_mode, install_date, last_checked, latest_available, install_dir, launcher_path, desktop_entry_path, source, slot)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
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
            source,
            slot,
        ])
        .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Update package version after update.
    pub fn update_package_version(&self, name: &str, new_version: &str) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE installed_packages SET version = ?, last_checked = ? WHERE name = ?",
                rusqlite::params![new_version, Utc::now().to_rfc3339(), name],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Update latest available version for a package.
    pub fn update_package_latest(&self, name: &str, latest_version: &str) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE installed_packages SET latest_available = ?, last_checked = ? WHERE name = ?",
                rusqlite::params![latest_version, Utc::now().to_rfc3339(), name],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Update latest available version for all packages from a specific repository.
    pub fn update_packages_by_repo_latest(
        &self,
        repo_name: &str,
        latest_version: &str,
    ) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE installed_packages SET latest_available = ?, last_checked = ? WHERE repo_name = ?",
                rusqlite::params![latest_version, Utc::now().to_rfc3339(), repo_name],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Get all installed packages.
    pub fn list_packages(&self) -> Result<Vec<PackageInfo>, IiError> {
        let mut stmt = self.db.prepare(
        "SELECT id, name, version, COALESCE(repo_name, ''), install_mode, install_date, last_checked, latest_available, install_dir, launcher_path, desktop_entry_path, source, slot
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

        self.append_git_packages_missing_from_installed(&mut packages)?;
        packages.sort_by(|a, b| {
            a.name
                .cmp(&b.name)
                .then_with(|| a.source.cmp(&b.source))
                .then_with(|| a.slot.cmp(&b.slot))
        });

        Ok(packages)
    }

    /// Get a specific package by name.
    pub fn get_package(&self, name: &str) -> Result<Option<PackageInfo>, IiError> {
        let mut stmt = self.db.prepare(
        "SELECT id, name, version, COALESCE(repo_name, ''), install_mode, install_date, last_checked, latest_available, install_dir, launcher_path, desktop_entry_path, source, slot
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

    /// Remove a package record.
    pub fn remove_package(&self, name: &str) -> Result<(), IiError> {
        self.db
            .execute("DELETE FROM installed_packages WHERE name = ?", [name])
            .to_db_result()?;
        Ok(())
    }

    fn append_git_packages_missing_from_installed(
        &self,
        packages: &mut Vec<PackageInfo>,
    ) -> Result<(), IiError> {
        if !self.table_exists("git_packages")? {
            return Ok(());
        }

        let mut stmt = self
            .db
            .prepare(
                "SELECT gp.id,
                        gp.name,
                        gp.version,
                        gp.repository_url,
                        COALESCE(gp.installed_at, ''),
                        NULLIF(gp.install_path, ''),
                        NULLIF(gp.binary_path, ''),
                        gp.desktop_entry_path,
                        gp.source_type,
                        COALESCE(NULLIF(gp.slot, ''), 'default')
                 FROM git_packages gp
                 WHERE gp.source_type IN ('git-github', 'git-gitlab')
                   AND NOT EXISTS (
                       SELECT 1
                       FROM installed_packages ip
                       WHERE ip.name = gp.name
                         AND ip.source = gp.source_type
                         AND ip.slot = COALESCE(NULLIF(gp.slot, ''), 'default')
                   )",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([], |row| {
                let source: String = row.get(8)?;
                Ok(PackageInfo {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    version: row.get(2)?,
                    repo_name: row.get(3)?,
                    install_mode: "git".to_string(),
                    install_date: row.get(4)?,
                    last_checked: None,
                    latest_available: None,
                    install_dir: row.get(5)?,
                    launcher_path: row.get(6)?,
                    desktop_entry_path: row.get(7)?,
                    source,
                    slot: row.get(9)?,
                })
            })
            .to_db_result()?;

        for pkg in rows {
            packages.push(pkg.to_db_result()?);
        }

        Ok(())
    }

    fn table_exists(&self, table_name: &str) -> Result<bool, IiError> {
        self.db
            .query_row(
                "SELECT COUNT(*) > 0
                 FROM sqlite_master
                 WHERE type = 'table' AND name = ?",
                [table_name],
                |row| row.get(0),
            )
            .map_err(IiError::DatabaseError)
    }
}

fn parse_operation_row(row: &Row<'_>) -> rusqlite::Result<Operation> {
    let action_str: String = row.get(1)?;
    let action = action_str.parse().map_err(|e: String| {
        rusqlite::Error::FromSqlConversionFailure(
            1,
            Type::Text,
            Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
        )
    })?;

    let source_str: String = row.get(3)?;
    let source = source_str.parse().map_err(|e: String| {
        rusqlite::Error::FromSqlConversionFailure(
            3,
            Type::Text,
            Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
        )
    })?;

    let timestamp_str: String = row.get(7)?;
    let timestamp = timestamp_str.parse().map_err(|e: chrono::ParseError| {
        rusqlite::Error::FromSqlConversionFailure(
            7,
            Type::Text,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        )
    })?;

    let details_json: Option<String> = row.get(6)?;
    let details = match details_json {
        Some(raw) => Some(serde_json::from_str::<OperationDetails>(&raw).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(
                6,
                Type::Text,
                Box::new(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    e.to_string(),
                )),
            )
        })?),
        None => None,
    };

    let undone_at = match row.get::<_, Option<String>>(11)? {
        Some(value) => Some(value.parse().map_err(|e: chrono::ParseError| {
            rusqlite::Error::FromSqlConversionFailure(
                11,
                Type::Text,
                Box::new(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    e.to_string(),
                )),
            )
        })?),
        None => None,
    };

    Ok(Operation {
        id: row.get(0)?,
        action,
        package: row.get(2)?,
        source,
        slot: row.get(4)?,
        version: row.get(5)?,
        details,
        timestamp,
        success: row.get::<_, i32>(8)? != 0,
        output: row.get(9)?,
        undone: row.get::<_, i32>(10)? != 0,
        undone_at,
        undone_by_id: row.get(12)?,
        command: row.get(13)?,
    })
}

fn source_to_db(source: &PackageSource) -> &'static str {
    match source {
        PackageSource::Native => "native",
        PackageSource::CrossDeb => "cross-deb",
        PackageSource::CrossRpm => "cross-rpm",
        PackageSource::CrossZst => "cross-zst",
        PackageSource::Tar => "tar",
        PackageSource::GitHub => "git-github",
        PackageSource::GitLab => "git-gitlab",
        PackageSource::AppImage => "appimage",
        PackageSource::Flatpak => "flatpak",
    }
}

/// Version comparison result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionCompare {
    /// First version is greater (update available)
    Greater,
    /// Versions are equal (up to date)
    Equal,
    /// Second version is greater (outdated repo)
    Lesser,
}

/// Compare two version strings handling different package formats.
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

/// Compare version strings using dpkg-style algorithm.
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

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn create_installed_packages_table(
        history: &History,
    ) -> Result<(), Box<dyn std::error::Error>> {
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
        Ok(())
    }

    #[test]
    fn test_history_operations_and_undo_redo() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");

        let history = History::new(&db_path)?;
        history.init()?;

        let id = history.record_install("vim")?;
        assert!(id > 0);

        let op = history.get_undo_operation(Some(id))?;
        let undo_id = history.record_undo(&op)?;
        assert!(undo_id > id);

        let now_undone = history.get(id)?;
        assert!(now_undone.undone);
        assert_eq!(now_undone.undone_by_id, Some(undo_id));

        let redo_target = history.get_redo_operation(Some(id))?;
        let redo_id = history.record_redo(&redo_target)?;
        assert!(redo_id > undo_id);

        let redone = history.get(id)?;
        assert!(!redone.undone);
        assert!(redone.undone_by_id.is_none());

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
        assert_eq!(op.source, PackageSource::Native);

        let vim_ops = history.get_package_history("vim")?;
        assert_eq!(vim_ops.len(), 2);
        assert_eq!(vim_ops[0].package, "vim");
        assert_eq!(vim_ops[1].package, "vim");

        Ok(())
    }

    #[test]
    fn test_history_list_filtered_applies_package_action_and_source_filters(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");

        let history = History::new(&db_path)?;
        history.init()?;

        history.record_install("vim")?;
        history.record_remove("vim")?;
        history.record_install_appimage("bat", None, Some("1.0.0"), None)?;

        let install_native = history.list_filtered(
            Some(10),
            Some("vim"),
            Some(Action::Install),
            Some(PackageSource::Native),
        )?;
        assert_eq!(install_native.len(), 1);
        assert_eq!(install_native[0].package, "vim");
        assert_eq!(install_native[0].action, Action::Install);
        assert_eq!(install_native[0].source, PackageSource::Native);

        let appimage_only = history.list_filtered(
            Some(10),
            None,
            Some(Action::InstallAppImage),
            Some(PackageSource::AppImage),
        )?;
        assert_eq!(appimage_only.len(), 1);
        assert_eq!(appimage_only[0].package, "bat");

        Ok(())
    }

    #[test]
    fn test_record_remove_for_installed_uses_install_details(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");

        let history = History::new(&db_path)?;
        history.init()?;
        create_installed_packages_table(&history)?;

        history.record_package(
            "repo",
            "bat",
            "1.0.0",
            "user",
            Some("/opt/ii/apps/bat"),
            Some("/usr/local/bin/bat"),
            Some("/usr/local/share/applications/bat.desktop"),
            "appimage",
            "nightly",
        )?;

        history.record_install_appimage(
            "bat",
            Some("nightly"),
            Some("1.0.0"),
            Some(OperationDetails::appimage(
                "https://example.com/bat.AppImage",
                Some("/opt/ii/apps/bat.AppImage".to_string()),
                Some("/usr/local/bin/bat".to_string()),
                Some("/usr/local/share/applications/bat.desktop".to_string()),
            )),
        )?;

        let remove_id = history.record_remove_for_installed("bat", Some("nightly"))?;
        let remove_op = history.get(remove_id)?;

        assert_eq!(remove_op.source, PackageSource::AppImage);
        assert_eq!(remove_op.slot, "nightly");
        assert!(matches!(
            remove_op.details,
            Some(OperationDetails::AppImage(_))
        ));

        Ok(())
    }

    #[test]
    fn test_last_undoable_and_last_undone_helpers() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");

        let history = History::new(&db_path)?;
        history.init()?;

        let id1 = history.record_install("a")?;
        let id2 = history.record_install("b")?;
        assert!(id2 > id1);

        let last = history.get_last_undoable()?.unwrap();
        assert_eq!(last.id, id2);

        let undone = history.get_undo_operation(Some(id2))?;
        history.record_undo(&undone)?;

        let last_undone = history.get_last_undone()?.unwrap();
        assert_eq!(last_undone.id, id2);

        Ok(())
    }

    #[test]
    fn test_package_info_round_trip() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");

        let history = History::new(&db_path)?;
        create_installed_packages_table(&history)?;

        // Record a package
        let id = history.record_package(
            "test-repo",
            "vscode",
            "1.95.0",
            "user",
            Some("/opt/ii/apps/vscode"),
            Some("/usr/local/bin/code"),
            Some("/usr/local/share/applications/code.desktop"),
            "test",
            "default",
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
        create_installed_packages_table(&history)?;

        // Record packages from different repositories
        history.record_package(
            "repo1",
            "app1",
            "1.0.0",
            "user",
            Some("/opt/app1"),
            None,
            None,
            "test",
            "default",
        )?;

        history.record_package(
            "repo2",
            "app2",
            "2.0.0",
            "system",
            Some("/opt/app2"),
            None,
            None,
            "test",
            "default",
        )?;

        let packages = history.list_packages()?;
        assert_eq!(packages.len(), 2);

        let app1 = history.get_package("app1")?.unwrap();
        assert_eq!(app1.repo_name, "repo1");
        assert_eq!(app1.install_mode, "user");

        let app2 = history.get_package("app2")?.unwrap();
        assert_eq!(app2.repo_name, "repo2");
        assert_eq!(app2.install_mode, "system");

        Ok(())
    }

    #[test]
    fn upsert_git_package_metadata_handles_not_null_checksum_column(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");
        let history = History::new(&db_path)?;

        history.db.execute(
            "CREATE TABLE git_packages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                source_type TEXT NOT NULL,
                repository_url TEXT NOT NULL,
                version TEXT NOT NULL,
                commit_hash TEXT,
                install_path TEXT NOT NULL,
                binary_path TEXT NOT NULL,
                desktop_entry_path TEXT,
                checksum TEXT NOT NULL,
                installed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                is_self INTEGER DEFAULT 0,
                asset_name TEXT,
                asset_format TEXT,
                slot TEXT NOT NULL DEFAULT 'default'
            )",
            [],
        )?;

        history.upsert_git_package_metadata(
            "opencode",
            "git-github",
            "https://github.com/anomalyco/opencode",
            "v1.14.18",
            None,
            "/home/user/.local/share/ii/apps/opencode",
            "/home/user/.local/bin/opencode",
            None,
            None,
            false,
            Some("opencode-linux-x64.tar.gz"),
            Some("TarGz"),
            "default",
        )?;

        let checksum: String = history.db.query_row(
            "SELECT checksum FROM git_packages WHERE name = 'opencode' LIMIT 1",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(checksum, "");

        Ok(())
    }

    #[test]
    fn upsert_git_package_metadata_migrates_legacy_unique_constraint_for_slots(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");
        let history = History::new(&db_path)?;

        history.db.execute(
            "CREATE TABLE git_packages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                source_type TEXT NOT NULL,
                repository_url TEXT NOT NULL,
                version TEXT NOT NULL,
                commit_hash TEXT,
                install_path TEXT NOT NULL,
                binary_path TEXT NOT NULL,
                desktop_entry_path TEXT,
                checksum TEXT,
                installed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                is_self INTEGER DEFAULT 0,
                asset_name TEXT,
                asset_format TEXT,
                slot TEXT NOT NULL DEFAULT 'default',
                UNIQUE(name, source_type)
            )",
            [],
        )?;

        history.upsert_git_package_metadata(
            "opencode",
            "git-github",
            "https://github.com/anomalyco/opencode",
            "v1.14.18",
            None,
            "/home/user/.local/share/ii/apps/opencode",
            "/home/user/.local/bin/opencode",
            None,
            None,
            false,
            Some("opencode-linux-x64.tar.gz"),
            Some("TarGz"),
            "default",
        )?;

        history.upsert_git_package_metadata(
            "opencode",
            "git-github",
            "https://github.com/anomalyco/opencode",
            "v1.14.18",
            None,
            "/home/user/.local/share/ii/apps/opencode-musl",
            "/home/user/.local/bin/opencode-musl",
            None,
            None,
            false,
            Some("opencode-linux-x64-musl.tar.gz"),
            Some("TarGz"),
            "musl",
        )?;

        let count: i64 = history.db.query_row(
            "SELECT COUNT(*) FROM git_packages WHERE name = 'opencode' AND source_type = 'git-github'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(count, 2);

        let mut stmt = history
            .db
            .prepare("SELECT slot FROM git_packages WHERE name = 'opencode' ORDER BY slot")?;
        let slots: Vec<String> = stmt
            .query_map([], |row| row.get(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        assert_eq!(slots, vec!["default".to_string(), "musl".to_string()]);

        Ok(())
    }

    #[test]
    fn list_packages_includes_git_slots_missing_from_installed_packages(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");
        let history = History::new(&db_path)?;
        history.init()?;
        create_installed_packages_table(&history)?;
        history.db.execute(
            "CREATE TABLE git_packages (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                source_type TEXT NOT NULL,
                repository_url TEXT NOT NULL,
                version TEXT NOT NULL,
                commit_hash TEXT,
                install_path TEXT NOT NULL,
                binary_path TEXT NOT NULL,
                desktop_entry_path TEXT,
                checksum TEXT,
                installed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                is_self INTEGER DEFAULT 0,
                asset_name TEXT,
                asset_format TEXT,
                slot TEXT NOT NULL DEFAULT 'default',
                UNIQUE(name, source_type, slot)
            )",
            [],
        )?;

        history.record_package(
            "",
            "opencode",
            "v1.14.18",
            "user",
            Some("/home/user/.local/share/ii/apps/opencode"),
            Some("/home/user/.local/bin/opencode"),
            None,
            "git-github",
            "default",
        )?;

        history.upsert_git_package_metadata(
            "opencode",
            "git-github",
            "https://github.com/anomalyco/opencode",
            "v1.14.18",
            None,
            "/home/user/.local/share/ii/apps/opencode",
            "/home/user/.local/bin/opencode",
            None,
            None,
            false,
            Some("opencode-linux-x64.tar.gz"),
            Some("TarGz"),
            "default",
        )?;

        history.upsert_git_package_metadata(
            "opencode",
            "git-github",
            "https://github.com/anomalyco/opencode",
            "v1.14.18",
            None,
            "/home/user/.local/share/ii/apps/opencode-musl",
            "/home/user/.local/bin/opencode-musl",
            None,
            None,
            false,
            Some("opencode-linux-x64-musl.tar.gz"),
            Some("TarGz"),
            "musl",
        )?;

        let packages = history.list_packages()?;
        let git_slots: Vec<String> = packages
            .iter()
            .filter(|pkg| pkg.name == "opencode" && pkg.source == "git-github")
            .map(|pkg| pkg.slot.clone())
            .collect();

        assert_eq!(git_slots, vec!["default".to_string(), "musl".to_string()]);

        Ok(())
    }

    #[test]
    fn test_update_packages_by_repo_latest() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("test.db");

        let history = History::new(&db_path)?;
        create_installed_packages_table(&history)?;

        // Record multiple packages from the same repository
        history.record_package(
            "vscode-repo",
            "vscode",
            "1.95.0",
            "user",
            Some("/opt/vscode"),
            None,
            None,
            "test",
            "default",
        )?;

        history.record_package(
            "vscode-repo",
            "code-insiders",
            "1.95.0",
            "user",
            Some("/opt/code-insiders"),
            None,
            None,
            "test",
            "default",
        )?;

        // Record a package from a different repository
        history.record_package(
            "other-repo",
            "other-package",
            "1.0.0",
            "user",
            Some("/opt/other"),
            None,
            None,
            "test",
            "default",
        )?;

        // Update all packages from vscode-repo
        history.update_packages_by_repo_latest("vscode-repo", "1.96.0")?;

        // Verify that packages from vscode-repo were updated
        let vscode = history.get_package("vscode")?.unwrap();
        assert_eq!(vscode.latest_available.as_deref(), Some("1.96.0"));
        assert!(vscode.has_update());

        let code_insiders = history.get_package("code-insiders")?.unwrap();
        assert_eq!(code_insiders.latest_available.as_deref(), Some("1.96.0"));
        assert!(code_insiders.has_update());

        // Verify that package from other-repo was NOT updated
        let other = history.get_package("other-package")?.unwrap();
        assert!(other.latest_available.is_none());
        assert!(!other.has_update());

        Ok(())
    }
}

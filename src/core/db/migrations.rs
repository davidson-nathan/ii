//! SQLite migration and inspection entry points.
use super::{configure, user_version};
use crate::core::{
    errors::{IiError, Result},
    schema::{SchemaManager, SCHEMA_VERSION},
};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::path::Path;

fn error(message: impl Into<String>) -> IiError {
    IiError::InvalidOperation(message.into())
}

/// Released migrations are immutable. Add a new entry when the schema changes.
struct Migration {
    from: u32,
    to: u32,
    apply: fn(&Connection) -> Result<()>,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        from: 0,
        to: 2,
        apply: SchemaManager::apply,
    },
    Migration {
        from: 1,
        to: 2,
        apply: SchemaManager::apply,
    },
];

fn migrate(conn: &Connection, mut version: u32) -> Result<()> {
    while version < SCHEMA_VERSION {
        let step = MIGRATIONS
            .iter()
            .find(|step| step.from == version)
            .ok_or_else(|| error(format!("No migration from schema {version}")))?;
        if step.to <= version || step.to > SCHEMA_VERSION {
            return Err(error("Invalid migration registry"));
        }
        (step.apply)(conn)?;
        version = user_version(conn)?;
        if version != step.to {
            return Err(error("Migration did not stamp its target version"));
        }
    }
    Ok(())
}

fn validate_identity(conn: &Connection) -> Result<()> {
    let count: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )
        .map_err(IiError::DatabaseError)?;
    if count == 0 {
        return Ok(());
    }
    let known: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('packages','operations','ii_installations','ii_installation_events')",
        [], |r| r.get(0)).map_err(IiError::DatabaseError)?;
    if known == 0 {
        return Err(error("Unrecognized database; refusing to modify it"));
    }
    Ok(())
}

pub fn inspect(path: &Path) -> Result<u32> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(IiError::DatabaseError)?;
    validate_identity(&conn)?;
    user_version(&conn)
}

fn backup(conn: &Connection, destination: &Path) -> Result<()> {
    if destination.exists() {
        return Err(error("Backup destination already exists"));
    }
    conn.execute("VACUUM INTO ?1", [destination.to_string_lossy().as_ref()])
        .map_err(IiError::DatabaseError)?;
    let copy = Connection::open_with_flags(destination, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(IiError::DatabaseError)?;
    let result: String = copy
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(IiError::DatabaseError)?;
    if result != "ok" {
        return Err(error("Backup integrity check failed"));
    }
    Ok(())
}

pub fn open(path: &Path) -> Result<Connection> {
    if path.exists() {
        let version = inspect(path)?;
        if version > SCHEMA_VERSION {
            return Err(error(format!("{} uses schema {version}; this ii supports {SCHEMA_VERSION}. Upgrade ii or use a compatible binary.", path.display())));
        }
    }
    let mut conn = Connection::open(path).map_err(IiError::DatabaseError)?;
    configure(&conn)?;
    let version = user_version(&conn)?;
    if version == SCHEMA_VERSION {
        return Ok(conn);
    }
    if version > SCHEMA_VERSION {
        return Err(error("Database schema is newer than ii"));
    }
    // Reserve the writer before rechecking the version. Another opener may have migrated it.
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(IiError::DatabaseError)?;
    let version = user_version(&tx)?;
    if version > SCHEMA_VERSION {
        return Err(error("Database schema is newer than ii"));
    }
    if version < SCHEMA_VERSION {
        if hold_path(path).exists() {
            return Err(error(
                "Database is held at an older schema after downgrade. Run ii db upgrade to resume.",
            ));
        }
        let tables: i64 = tx.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'", [], |r| r.get(0)).map_err(IiError::DatabaseError)?;
        if version == 0 && tables > 0 {
            let known: i64 = tx.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('packages','operations','ii_installations','ii_installation_events')", [], |r| r.get(0)).map_err(IiError::DatabaseError)?;
            if known == 0 {
                return Err(error("Unrecognized unversioned database"));
            }
        }
        // VACUUM cannot run inside a transaction. Use a separate read connection while
        // the reserved writer prevents concurrent commits.
        if tables > 0 {
            let dir = tempfile::Builder::new()
                .prefix("ii-migration-")
                .tempdir_in(path.parent().unwrap_or(Path::new(".")))?;
            let snapshot = dir.path().join("before.db");
            let reader = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(IiError::DatabaseError)?;
            backup(&reader, &snapshot)?;
            let retained = dir.keep();
            eprintln!("Database backup: {}", retained.join("before.db").display());
        }
        migrate(&tx, version)?;
        let violation: Option<String> = tx
            .query_row(
                "SELECT 'foreign key violation' FROM pragma_foreign_key_check LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(IiError::DatabaseError)?;
        if violation.is_some() {
            return Err(error("Migration failed foreign key validation"));
        }
    }
    tx.commit().map_err(IiError::DatabaseError)?;
    Ok(conn)
}

use rusqlite::OptionalExtension;

pub fn snapshot(path: &Path, destination: &Path) -> Result<()> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(IiError::DatabaseError)?;
    backup(&conn, destination)
}

pub fn hold_path(path: &Path) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".ii-schema-hold");
    name.into()
}

pub fn upgrade(path: &Path) -> Result<()> {
    let hold = hold_path(path);
    let saved = if hold.exists() {
        Some(std::fs::read(&hold)?)
    } else {
        None
    };
    if saved.is_some() {
        std::fs::remove_file(&hold)?;
    }
    match open(path) {
        Ok(_) => Ok(()),
        Err(e) => {
            if let Some(data) = saved {
                std::fs::write(hold, data)?;
            }
            Err(e)
        }
    }
}

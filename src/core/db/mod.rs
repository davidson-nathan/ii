//! Database connection factory, column lists, and enum registry.
//!
//! All SQLite connections should be opened through [`open`] or [`open_in_memory`]
//! so pragmas (WAL, busy_timeout, foreign_keys) and the current schema apply
//! exactly once per open.
//!
//! Pre-release policy: only the current schema exists in code. There is no
//! upgrade path from older alpha shapes. After public release, introduce a
//! migration runner keyed off [`crate::core::schema::SCHEMA_VERSION`].

pub mod columns;
pub mod enum_registry;

use std::path::Path;

use rusqlite::Connection;

use crate::core::errors::{IiError, Result};
use crate::core::schema::SchemaManager;

/// Open a file-backed SQLite database, apply pragmas, and create the current schema.
pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path).map_err(IiError::DatabaseError)?;
    configure(&conn)?;
    SchemaManager::apply(&conn)?;
    Ok(conn)
}

/// Open an in-memory SQLite database, apply pragmas, and create the current schema.
pub fn open_in_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory().map_err(IiError::DatabaseError)?;
    configure(&conn)?;
    SchemaManager::apply(&conn)?;
    Ok(conn)
}

/// Configure connection pragmas without applying schema.
///
/// Prefer [`open`] / [`open_in_memory`] for normal use. This is exposed for
/// tests and for callers that already hold a connection.
pub fn configure(conn: &Connection) -> Result<()> {
    // WAL is a no-op / returns "memory" for pure in-memory DBs; that is fine.
    conn.pragma_update(None, "journal_mode", "WAL")
        .map_err(IiError::DatabaseError)?;
    conn.pragma_update(None, "busy_timeout", 5000i32)
        .map_err(IiError::DatabaseError)?;
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(IiError::DatabaseError)?;
    conn.pragma_update(None, "synchronous", "NORMAL")
        .map_err(IiError::DatabaseError)?;
    Ok(())
}

/// Read the stamped schema generation from `PRAGMA user_version`.
pub fn user_version(conn: &Connection) -> Result<u32> {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(IiError::DatabaseError)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::schema::SCHEMA_VERSION;
    use tempfile::NamedTempFile;

    #[test]
    fn open_in_memory_applies_current_schema() {
        let conn = open_in_memory().unwrap();
        let v = user_version(&conn).unwrap();
        assert_eq!(v, SCHEMA_VERSION);
        let packages: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='packages'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(packages, 1);
    }

    #[test]
    fn open_file_sets_pragmas() {
        let temp = NamedTempFile::new().unwrap();
        let conn = open(temp.path()).unwrap();

        let fk: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fk, 1);

        let busy: i64 = conn
            .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
            .unwrap();
        assert_eq!(busy, 5000);

        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode.to_lowercase(), "wal");
    }

    #[test]
    fn apply_is_idempotent() {
        let conn = open_in_memory().unwrap();
        let v1 = user_version(&conn).unwrap();
        SchemaManager::apply(&conn).unwrap();
        let v2 = user_version(&conn).unwrap();
        assert_eq!(v1, v2);
        assert_eq!(v1, SCHEMA_VERSION);
    }
}

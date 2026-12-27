//! Transaction manager for atomic operations and undo functionality
//!
//! This module provides transaction tracking and undo capabilities similar
//! to DNF and nala package managers.

use crate::core::time::Timestamp;
use rusqlite::{params, Connection};

use crate::core::errors::IiError;
use crate::core::DbResultExt;

/// Transaction status
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransactionStatus {
    Pending,
    Committed,
    RolledBack,
    /// Value written by a newer ii; preserved for forward compatibility
    Unknown(String),
}

impl TransactionStatus {
    pub fn as_str(&self) -> &str {
        match self {
            TransactionStatus::Pending => "pending",
            TransactionStatus::Committed => "committed",
            TransactionStatus::RolledBack => "rolled_back",
            TransactionStatus::Unknown(s) => s.as_str(),
        }
    }
}

impl std::str::FromStr for TransactionStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        use crate::core::db::enum_registry;
        match enum_registry::canonicalize(&enum_registry::TRANSACTION_STATUS, s) {
            Some("pending") => Ok(TransactionStatus::Pending),
            Some("committed") => Ok(TransactionStatus::Committed),
            Some("rolled_back") => Ok(TransactionStatus::RolledBack),
            // Map other known registry values that are not first-class variants
            Some(other) => Ok(TransactionStatus::Unknown(other.to_string())),
            None => Ok(TransactionStatus::Unknown(s.to_string())),
        }
    }
}

/// Transaction action type
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransactionAction {
    Install,
    Remove,
    Update,
    Purge,
    /// Value written by a newer ii; preserved for forward compatibility
    Unknown(String),
}

impl TransactionAction {
    pub fn as_str(&self) -> &str {
        match self {
            TransactionAction::Install => "install",
            TransactionAction::Remove => "remove",
            TransactionAction::Update => "update",
            TransactionAction::Purge => "purge",
            TransactionAction::Unknown(s) => s.as_str(),
        }
    }

    fn validate_for_write(&self) -> Result<(), IiError> {
        if let TransactionAction::Unknown(value) = self {
            return Err(IiError::ValidationError(format!(
                "Unknown transaction action: {}",
                value
            )));
        }

        crate::core::db::enum_registry::require_canonical(
            &crate::core::db::enum_registry::ACTION,
            self.as_str(),
            "transaction action",
        )
        .map(|_| ())
        .map_err(IiError::ValidationError)
    }
}

impl std::str::FromStr for TransactionAction {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        use crate::core::db::enum_registry;

        match enum_registry::canonicalize(&enum_registry::ACTION, s) {
            Some("install") => Ok(TransactionAction::Install),
            Some("remove") => Ok(TransactionAction::Remove),
            Some("update") => Ok(TransactionAction::Update),
            Some("purge") => Ok(TransactionAction::Purge),
            Some(other) => Ok(TransactionAction::Unknown(other.to_string())),
            None => Ok(TransactionAction::Unknown(s.to_string())),
        }
    }
}

impl TransactionAction {
    /// Get the reverse action for undo
    pub fn reverse(&self) -> Result<Self, IiError> {
        match self {
            TransactionAction::Install => Ok(TransactionAction::Remove),
            TransactionAction::Remove => Ok(TransactionAction::Install),
            TransactionAction::Update => Ok(TransactionAction::Update),
            TransactionAction::Purge => Ok(TransactionAction::Install),
            TransactionAction::Unknown(value) => Err(IiError::InvalidOperation(format!(
                "Unknown transaction action '{}' cannot be undone",
                value
            ))),
        }
    }
}

/// Transaction information
#[derive(Debug, Clone)]
pub struct Transaction {
    pub id: i64,
    pub status: TransactionStatus,
    pub started_at: Timestamp,
    pub completed_at: Option<Timestamp>,
    pub error_message: Option<String>,
    pub snapshot_id: Option<i64>,
}

/// Transaction item (individual operation within a transaction)
#[derive(Debug, Clone)]
pub struct TransactionItem {
    pub id: i64,
    pub transaction_id: i64,
    pub action: TransactionAction,
    pub package_name: String,
    pub repository_id: Option<i64>,
    pub old_version: Option<String>,
    pub new_version: Option<String>,
    pub success: bool,
    pub error_message: Option<String>,
}

/// File manifest entry for tracking installed files
#[derive(Debug, Clone)]
pub struct FileManifest {
    pub id: i64,
    pub transaction_id: i64,
    pub package_name: String,
    pub file_path: String,
    pub file_type: String,
    pub checksum: Option<String>,
    pub permissions: Option<String>,
    pub size: Option<i64>,
    pub backup_path: Option<String>,
}

/// Transaction manager
pub struct TransactionManager<'a> {
    db: &'a Connection,
}

impl<'a> TransactionManager<'a> {
    /// Create a new transaction manager
    pub fn new(db: &'a Connection) -> Self {
        Self { db }
    }

    /// Begin a new transaction
    pub fn begin_transaction(&self, snapshot_id: Option<i64>) -> Result<i64, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "INSERT INTO transactions (status, started_at, snapshot_id)
             VALUES (?, ?, ?)",
            )
            .to_db_result()?;

        stmt.execute(params![
            TransactionStatus::Pending.as_str(),
            Timestamp::now().to_rfc3339(),
            snapshot_id,
        ])
        .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Commit a transaction
    pub fn commit_transaction(&self, transaction_id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE transactions SET status = ?, completed_at = ? WHERE id = ?",
                params![
                    TransactionStatus::Committed.as_str(),
                    Timestamp::now().to_rfc3339(),
                    transaction_id,
                ],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Rollback a transaction
    pub fn rollback_transaction(
        &self,
        transaction_id: i64,
        error_message: Option<&str>,
    ) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE transactions SET status = ?, completed_at = ?, error_message = ? WHERE id = ?",
                params![
                    TransactionStatus::RolledBack.as_str(),
                    Timestamp::now().to_rfc3339(),
                    error_message,
                    transaction_id,
                ],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Add an item to a transaction
    pub fn add_transaction_item(
        &self,
        transaction_id: i64,
        action: TransactionAction,
        package_name: &str,
        repository_id: Option<i64>,
        old_version: Option<&str>,
        new_version: Option<&str>,
    ) -> Result<i64, IiError> {
        action.validate_for_write()?;
        let mut stmt = self.db.prepare(
            "INSERT INTO transaction_items (transaction_id, action, package_name, repository_id, old_version, new_version)
             VALUES (?, ?, ?, ?, ?, ?)"
        ).to_db_result()?;

        stmt.execute(params![
            transaction_id,
            action.as_str(),
            package_name,
            repository_id,
            old_version,
            new_version,
        ])
        .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Mark a transaction item as successful
    pub fn mark_item_success(&self, item_id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE transaction_items SET success = 1 WHERE id = ?",
                [item_id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Mark a transaction item as failed
    pub fn mark_item_failed(&self, item_id: i64, error_message: &str) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE transaction_items SET success = 0, error_message = ? WHERE id = ?",
                params![error_message, item_id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Get a transaction by ID
    pub fn get_transaction(&self, id: i64) -> Result<Option<Transaction>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT id, status, started_at, completed_at, error_message, snapshot_id
             FROM transactions WHERE id = ?",
            )
            .to_db_result()?;

        let result = stmt.query_row([id], |row| {
            Ok(Transaction {
                id: row.get("id")?,
                status: row
                    .get::<_, String>("status")?
                    .parse::<TransactionStatus>()
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?,
                started_at: parse_datetime(row.get("started_at")?)?,
                completed_at: parse_optional_datetime(row.get("completed_at")?)?,
                error_message: row.get("error_message")?,
                snapshot_id: row.get("snapshot_id")?,
            })
        });

        match result {
            Ok(tx) => Ok(Some(tx)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Get items for a transaction
    pub fn get_transaction_items(
        &self,
        transaction_id: i64,
    ) -> Result<Vec<TransactionItem>, IiError> {
        let mut stmt = self.db.prepare(
            "SELECT id, transaction_id, action, package_name, repository_id, old_version, new_version, success, error_message
             FROM transaction_items WHERE transaction_id = ? ORDER BY id"
        ).to_db_result()?;

        let rows = stmt
            .query_map([transaction_id], |row| {
                Ok(TransactionItem {
                    id: row.get("id")?,
                    transaction_id: row.get("transaction_id")?,
                    action: row
                        .get::<_, String>("action")?
                        .parse::<TransactionAction>()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?,
                    package_name: row.get("package_name")?,
                    repository_id: row.get("repository_id")?,
                    old_version: row.get("old_version")?,
                    new_version: row.get("new_version")?,
                    success: row.get::<_, i32>("success")? != 0,
                    error_message: row.get("error_message")?,
                })
            })
            .to_db_result()?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row.to_db_result()?);
        }
        Ok(items)
    }

    /// List recent transactions
    pub fn list_transactions(&self, limit: Option<usize>) -> Result<Vec<Transaction>, IiError> {
        let limit = limit.unwrap_or(20);

        let mut stmt = self
            .db
            .prepare(
                "SELECT id, status, started_at, completed_at, error_message, snapshot_id
             FROM transactions ORDER BY id DESC LIMIT ?",
            )
            .to_db_result()?;

        let rows = stmt
            .query_map([limit as i64], |row| {
                Ok(Transaction {
                    id: row.get("id")?,
                    status: row
                        .get::<_, String>("status")?
                        .parse::<TransactionStatus>()
                        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?,
                    started_at: parse_datetime(row.get("started_at")?)?,
                    completed_at: parse_optional_datetime(row.get("completed_at")?)?,
                    error_message: row.get("error_message")?,
                    snapshot_id: row.get("snapshot_id")?,
                })
            })
            .to_db_result()?;

        let mut transactions = Vec::new();
        for row in rows {
            transactions.push(row.to_db_result()?);
        }
        Ok(transactions)
    }

    /// Add a file manifest entry
    #[allow(clippy::too_many_arguments)]
    pub fn add_file_manifest(
        &self,
        transaction_id: i64,
        package_name: &str,
        file_path: &str,
        file_type: &str,
        checksum: Option<&str>,
        permissions: Option<&str>,
        size: Option<i64>,
        backup_path: Option<&str>,
    ) -> Result<i64, IiError> {
        let mut stmt = self.db.prepare(
            "INSERT INTO file_manifests (transaction_id, package_name, file_path, file_type, checksum, permissions, size, backup_path)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)"
        ).to_db_result()?;

        stmt.execute(params![
            transaction_id,
            package_name,
            file_path,
            file_type,
            checksum,
            permissions,
            size,
            backup_path,
        ])
        .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Undo a transaction (reverse all successful items)
    pub fn undo_transaction(&self, transaction_id: i64) -> Result<UndoPlan, IiError> {
        let tx = self
            .get_transaction(transaction_id)?
            .ok_or_else(|| IiError::DatabaseError(rusqlite::Error::QueryReturnedNoRows))?;

        if tx.status != TransactionStatus::Committed {
            return Err(IiError::DatabaseError(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT),
                Some("Cannot undo a transaction that is not committed".to_string()),
            )));
        }

        let items = self.get_transaction_items(transaction_id)?;
        let mut undo_items = Vec::new();
        for item in items.into_iter().filter(|item| item.success) {
            undo_items.push(UndoItem {
                action: item.action.reverse()?,
                package_name: item.package_name,
                repository_id: item.repository_id,
                old_version: item.new_version.clone(),
                new_version: item.old_version.clone(),
            });
        }

        Ok(UndoPlan {
            transaction_id,
            original_transaction: tx,
            undo_items,
        })
    }
}

/// Undo plan for reversing a transaction
#[derive(Debug, Clone)]
pub struct UndoPlan {
    pub transaction_id: i64,
    pub original_transaction: Transaction,
    pub undo_items: Vec<UndoItem>,
}

/// Individual undo item
#[derive(Debug, Clone)]
pub struct UndoItem {
    pub action: TransactionAction,
    pub package_name: String,
    pub repository_id: Option<i64>,
    pub old_version: Option<String>,
    pub new_version: Option<String>,
}

/// Helper function to parse datetime strings
fn parse_datetime(s: String) -> Result<Timestamp, rusqlite::Error> {
    s.parse()
        .map_err(|e: crate::core::time::ParseTimestampError| {
            rusqlite::Error::ToSqlConversionFailure(e.into())
        })
}

/// Helper function to parse optional datetime strings
fn parse_optional_datetime(s: Option<String>) -> Result<Option<Timestamp>, rusqlite::Error> {
    match s {
        Some(s) => parse_datetime(s).map(Some),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;

    fn open_test_db() -> (NamedTempFile, Connection) {
        let temp = NamedTempFile::new().unwrap();
        let db = crate::core::db::open(temp.path()).unwrap();
        (temp, db)
    }

    #[test]
    fn test_transaction_lifecycle() {
        let (_temp, db) = open_test_db();

        let tx_mgr = TransactionManager::new(&db);

        // Begin transaction
        let tx_id = tx_mgr.begin_transaction(None).unwrap();
        assert!(tx_id > 0);

        // Add item
        let item_id = tx_mgr
            .add_transaction_item(
                tx_id,
                TransactionAction::Install,
                "test-package",
                None,
                None,
                Some("1.0.0"),
            )
            .unwrap();
        assert!(item_id > 0);

        // Mark item as successful
        tx_mgr.mark_item_success(item_id).unwrap();

        // Commit transaction
        tx_mgr.commit_transaction(tx_id).unwrap();

        // Get transaction
        let tx = tx_mgr.get_transaction(tx_id).unwrap();
        assert!(tx.is_some());
        assert_eq!(tx.unwrap().status, TransactionStatus::Committed);
    }

    #[test]
    fn test_undo_plan() {
        let (_temp, db) = open_test_db();

        let tx_mgr = TransactionManager::new(&db);

        // Begin and commit a transaction
        let tx_id = tx_mgr.begin_transaction(None).unwrap();
        let item_id = tx_mgr
            .add_transaction_item(
                tx_id,
                TransactionAction::Install,
                "test-package",
                None,
                None,
                Some("1.0.0"),
            )
            .unwrap();
        tx_mgr.mark_item_success(item_id).unwrap();
        tx_mgr.commit_transaction(tx_id).unwrap();

        // Create undo plan
        let plan = tx_mgr.undo_transaction(tx_id).unwrap();
        assert_eq!(plan.undo_items.len(), 1);
        assert_eq!(plan.undo_items[0].action, TransactionAction::Remove);
    }

    #[test]
    fn transaction_items_read_unknown_actions() {
        let (_temp, db) = open_test_db();
        let tx_mgr = TransactionManager::new(&db);
        let tx_id = tx_mgr.begin_transaction(None).unwrap();

        db.execute(
            "INSERT INTO transaction_items (transaction_id, action, package_name) VALUES (?, ?, ?)",
            rusqlite::params![tx_id, "future-action", "future-package"],
        )
        .unwrap();

        let items = tx_mgr.get_transaction_items(tx_id).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(
            items[0].action,
            TransactionAction::Unknown("future-action".to_string())
        );
    }

    #[test]
    fn transaction_items_reject_unknown_actions_on_write() {
        let (_temp, db) = open_test_db();
        let tx_mgr = TransactionManager::new(&db);
        let tx_id = tx_mgr.begin_transaction(None).unwrap();

        let err = tx_mgr
            .add_transaction_item(
                tx_id,
                TransactionAction::Unknown("future-action".to_string()),
                "future-package",
                None,
                None,
                None,
            )
            .unwrap_err();

        assert!(matches!(err, IiError::ValidationError(_)));
        let count: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM transaction_items WHERE transaction_id = ?",
                [tx_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn undo_rejects_unknown_transaction_actions() {
        let (_temp, db) = open_test_db();
        let tx_mgr = TransactionManager::new(&db);
        let tx_id = tx_mgr.begin_transaction(None).unwrap();

        db.execute(
            "INSERT INTO transaction_items (transaction_id, action, package_name, success) VALUES (?, ?, ?, 1)",
            rusqlite::params![tx_id, "future-action", "future-package"],
        )
        .unwrap();
        tx_mgr.commit_transaction(tx_id).unwrap();

        let err = tx_mgr.undo_transaction(tx_id).unwrap_err();
        match err {
            IiError::InvalidOperation(message) => {
                assert!(message.contains("future-action"));
            }
            other => panic!("expected InvalidOperation, got {:?}", other),
        }
    }
}

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use crate::core::errors::{IiError, Result};
use std::fs;

/// A step in the installation process that can be rolled back
#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum TransactionStep {
    /// File downloaded to a temporary location
    Download { url: String, target: PathBuf },
    /// Archive extracted to a target directory
    Extract { archive: PathBuf, target: PathBuf },
    /// Directory created
    CreateDir { path: PathBuf },
    /// File or directory moved/renamed
    Move { source: PathBuf, target: PathBuf },
    /// Checksum verification passed (informational, no rollback action needed usually)
    VerifyChecksum { file: PathBuf },
}

/// A transaction log for tracking installation progress and enabling rollback
#[derive(Serialize, Deserialize, Debug)]
pub struct Transaction {
    pub id: String,
    pub journal_path: PathBuf,
    pub steps: Vec<TransactionStep>,
    pub committed: bool,
}

impl Transaction {
    /// Create a new transaction
    pub fn new(id: &str, journal_dir: &Path) -> Result<Self> {
        let journal_path = journal_dir.join(format!("{}.json", id));
        
        // Ensure journal directory exists
        if !journal_dir.exists() {
            fs::create_dir_all(journal_dir).map_err(IiError::IoError)?;
        }
        
        let tx = Self {
            id: id.to_string(),
            journal_path,
            steps: Vec::new(),
            committed: false,
        };
        tx.save()?;
        Ok(tx)
    }

    /// Load an existing transaction from disk
    pub fn load(journal_path: &Path) -> Result<Self> {
        let file = fs::File::open(journal_path).map_err(IiError::IoError)?;
        let tx: Transaction = serde_json::from_reader(file)
            .map_err(|e| IiError::Unknown(format!("Failed to parse transaction log: {}", e)))?;
        Ok(tx)
    }

    /// Save the transaction state to disk
    fn save(&self) -> Result<()> {
        let f = fs::File::create(&self.journal_path).map_err(IiError::IoError)?;
        serde_json::to_writer_pretty(f, &self)
            .map_err(|e| IiError::Unknown(format!("Failed to serialize transaction log: {}", e)))?;
        Ok(())
    }

    /// Add a step to the transaction log
    pub fn add_step(&mut self, step: TransactionStep) -> Result<()> {
        self.steps.push(step);
        self.save()
    }

    /// Commit the transaction (success)
    /// Deletes the journal file as the operation is complete.
    pub fn commit(mut self) -> Result<()> {
        self.committed = true;
        // In a real WAL, we might keep a "committed" record, 
        // but for now, deleting the journal indicates success.
        if self.journal_path.exists() {
             fs::remove_file(&self.journal_path).map_err(IiError::IoError)?;
        }
        Ok(())
    }
    
    /// Rollback the transaction (failure/abort)
    /// Reverses all steps in reverse order.
    pub fn rollback(&self) -> Result<()> {
        if self.committed {
             return Ok(());
        }
        
        tracing::warn!("Rolling back transaction {}", self.id);
        
        // Iterate in reverse
        for step in self.steps.iter().rev() {
            match step {
                TransactionStep::CreateDir { path } => {
                     if path.exists() {
                         tracing::info!("Rollback: Removing directory {}", path.display());
                         // Remove recursively to ensure we clean up anything put inside
                         let _ = fs::remove_dir_all(path);
                     }
                },
                TransactionStep::Download { target, .. } => {
                    if target.exists() {
                        tracing::info!("Rollback: Removing download {}", target.display());
                        let _ = fs::remove_file(target);
                    }
                },
                TransactionStep::Extract { target, .. } => {
                    if target.exists() {
                         tracing::info!("Rollback: Removing extracted content {}", target.display());
                         let _ = fs::remove_dir_all(target);
                    }
                },
                TransactionStep::Move { target, source: _ } => {
                    // Ideally we move it back if source doesn't exist?
                    // But in an install context, 'Move' usually means staging -> final.
                    // So we just delete 'final'.
                    if target.exists() {
                        tracing::info!("Rollback: Removing installed file {}", target.display());
                        let _ = fs::remove_file(target).or_else(|_| fs::remove_dir_all(target));
                    }
                    // Optional: If this was a rename (A->B), we might want to restore A.
                    // But for now assume we are moving temp artifacts to final destinations.
                    // If we overwrote something, we'd need a 'Backup' step to restore from.
                    // TODO: Add Backup step for updates.
                },
                TransactionStep::VerifyChecksum { .. } => {
                    // No action needed
                }
            }
        }
        
        // cleanup journal
        if self.journal_path.exists() {
             fs::remove_file(&self.journal_path).map_err(IiError::IoError)?;
        }
        
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::Builder;

    #[test]
    fn test_transaction_create_commit() {
        let temp_dir = Builder::new().prefix("ii-test-journal").tempdir().unwrap();
        let journal_dir = temp_dir.path();
        
        let mut tx = Transaction::new("test-tx-1", journal_dir).unwrap();
        assert!(tx.journal_path.exists());
        
        tx.add_step(TransactionStep::CreateDir { path: PathBuf::from("/tmp/test") }).unwrap();
        
        // Verify content
        let loaded = Transaction::load(&tx.journal_path).unwrap();
        assert_eq!(loaded.id, "test-tx-1");
        assert_eq!(loaded.steps.len(), 1);
        
        tx.commit().unwrap();
        assert!(!journal_dir.join("test-tx-1.json").exists());
    }

    #[test]
    fn test_transaction_rollback() {
        let temp_dir = Builder::new().prefix("ii-test-journal").tempdir().unwrap();
        let journal_dir = temp_dir.path();
        // Create a dummy file to simulate an action
        let action_file = temp_dir.path().join("created_file.txt");
        fs::write(&action_file, "content").unwrap();
        
        let mut tx = Transaction::new("test-tx-2", journal_dir).unwrap();
        tx.add_step(TransactionStep::Download { 
            url: "http://example.com".to_string(), 
            target: action_file.clone() 
        }).unwrap();
        
        assert!(action_file.exists());
        
        tx.rollback().unwrap();
        
        assert!(!action_file.exists(), "File should be deleted on rollback");
        assert!(!journal_dir.join("test-tx-2.json").exists(), "Journal should be deleted");
    }
}

use crate::core::errors::{IiError, Result};
use crate::core::IoResultExt;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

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
    /// Previous ii-managed content moved aside before a replacement.
    ///
    /// The step is written before the move so recovery can restore the
    /// previous content if the process stops during the replacement.
    Backup {
        source: PathBuf,
        backup_path: PathBuf,
    },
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

/// Result of attempting recovery for every transaction journal found at startup.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct TransactionRecoveryReport {
    pub recovered: Vec<String>,
    pub failures: Vec<String>,
}

impl Transaction {
    /// Create a new transaction
    pub fn new(id: &str, journal_dir: &Path) -> Result<Self> {
        let journal_path = journal_dir.join(format!("{}.json", id));

        // Ensure journal directory exists
        if !journal_dir.exists() {
            fs::create_dir_all(journal_dir).to_io_result()?;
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
        let file = fs::File::open(journal_path).to_io_result()?;
        let tx: Transaction = serde_json::from_reader(file)
            .map_err(|e| IiError::Unknown(format!("Failed to parse transaction log: {}", e)))?;
        Ok(tx)
    }

    /// Save the transaction state to disk
    fn save(&self) -> Result<()> {
        let temporary_path = self.journal_path.with_extension("json.tmp");
        let file = fs::File::create(&temporary_path).to_io_result()?;
        serde_json::to_writer_pretty(&file, &self)
            .map_err(|e| IiError::Unknown(format!("Failed to serialize transaction log: {}", e)))?;
        file.sync_all().to_io_result()?;
        fs::rename(&temporary_path, &self.journal_path).to_io_result()?;
        Ok(())
    }

    /// Add a step to the transaction log
    pub fn add_step(&mut self, step: TransactionStep) -> Result<()> {
        self.steps.push(step);
        self.save()
    }

    /// Move existing content aside and record how to restore it.
    ///
    /// `backup_path` must be a sibling on the same filesystem as `source` so
    /// the move is atomic. The journal is updated before the filesystem move.
    pub fn backup_existing(&mut self, source: &Path, backup_path: &Path) -> Result<bool> {
        if !path_exists(source) {
            return Ok(false);
        }
        if path_exists(backup_path) {
            return Err(IiError::InvalidOperation(format!(
                "Refusing to overwrite transaction backup {}",
                backup_path.display()
            )));
        }

        self.add_step(TransactionStep::Backup {
            source: source.to_path_buf(),
            backup_path: backup_path.to_path_buf(),
        })?;
        fs::rename(source, backup_path).to_io_result()?;
        Ok(true)
    }

    /// Move a staged path into its final location and record the move first.
    pub fn move_path(&mut self, source: &Path, target: &Path) -> Result<()> {
        self.add_step(TransactionStep::Move {
            source: source.to_path_buf(),
            target: target.to_path_buf(),
        })?;
        fs::rename(source, target).to_io_result()
    }

    /// Commit the transaction (success)
    /// Deletes the journal file as the operation is complete.
    pub fn commit(mut self) -> Result<()> {
        self.committed = true;
        // Persist the commit before removing backups. If the process stops
        // during cleanup, recovery leaves completed content in place.
        self.save()?;
        if let Err(error) = self.finalize_committed_transaction() {
            tracing::warn!(
                "Transaction {} committed but cleanup is pending: {}",
                self.id,
                error
            );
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

        let mut failures = Vec::new();

        // Iterate in reverse so a newly installed path is removed before its
        // prior content is restored from a backup.
        for step in self.steps.iter().rev() {
            let result = match step {
                TransactionStep::CreateDir { path } => {
                    if path_exists(path) {
                        tracing::info!("Rollback: Removing directory {}", path.display());
                        remove_path(path)
                    } else {
                        Ok(())
                    }
                }
                TransactionStep::Download { target, .. } => {
                    if path_exists(target) {
                        tracing::info!("Rollback: Removing download {}", target.display());
                        remove_path(target)
                    } else {
                        Ok(())
                    }
                }
                TransactionStep::Extract { target, .. } => {
                    if path_exists(target) {
                        tracing::info!("Rollback: Removing extracted content {}", target.display());
                        remove_path(target)
                    } else {
                        Ok(())
                    }
                }
                TransactionStep::Move { target, source: _ } => {
                    // Staged moves are compensated by deleting their target.
                    // A preceding Backup step restores any replaced content.
                    if path_exists(target) {
                        tracing::info!("Rollback: Removing installed file {}", target.display());
                        remove_path(target)
                    } else {
                        Ok(())
                    }
                }
                TransactionStep::Backup {
                    source,
                    backup_path,
                } => {
                    if path_exists(backup_path) {
                        tracing::info!(
                            "Rollback: Restoring backup {} to {}",
                            backup_path.display(),
                            source.display()
                        );
                        if path_exists(source) {
                            remove_path(source).and_then(|_| fs::rename(backup_path, source))
                        } else {
                            fs::rename(backup_path, source)
                        }
                    } else {
                        Ok(())
                    }
                }
                TransactionStep::VerifyChecksum { .. } => {
                    // No action needed
                    Ok(())
                }
            };

            if let Err(error) = result {
                let detail = format!("{}: {}", rollback_step_name(step), error);
                tracing::error!("Rollback step failed: {}", detail);
                failures.push(detail);
            }
        }

        if failures.is_empty() {
            if self.journal_path.exists() {
                fs::remove_file(&self.journal_path).to_io_result()?;
            }
            tracing::info!("Rollback completed for transaction {}", self.id);
            return Ok(());
        }

        Err(IiError::IoError(io::Error::other(format!(
            "Rollback for transaction {} was incomplete: {}. The journal remains at {}. {}",
            self.id,
            failures.join("; "),
            self.journal_path.display(),
            rollback_guidance(&failures)
        ))))
    }

    /// Recover interrupted transactions from a journal directory.
    ///
    /// Committed journals are never compensated. Incomplete journals are
    /// rolled back before normal workflows start.
    pub fn recover_pending(journal_dir: &Path) -> Result<TransactionRecoveryReport> {
        if !journal_dir.exists() {
            return Ok(TransactionRecoveryReport::default());
        }

        let mut report = TransactionRecoveryReport::default();
        let mut journal_paths = Vec::new();
        for entry in fs::read_dir(journal_dir).to_io_result()? {
            let path = match entry {
                Ok(entry) => entry.path(),
                Err(error) => {
                    report.failures.push(format!(
                        "Could not read a transaction journal entry: {error}"
                    ));
                    continue;
                }
            };
            if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
                continue;
            }
            journal_paths.push(path);
        }
        journal_paths.sort();

        for path in journal_paths {
            let tx = match Self::load(&path) {
                Ok(tx) => tx,
                Err(error) => {
                    report.failures.push(format!(
                        "Could not read interrupted transaction journal {}: {}. Preserve this file and inspect the affected ii-managed path before removing it.",
                        path.display(),
                        error
                    ));
                    continue;
                }
            };
            if !tx.committed {
                let id = tx.id.clone();
                if let Err(error) = tx.rollback() {
                    report
                        .failures
                        .push(format!("Could not recover transaction {id}: {error}"));
                } else {
                    report.recovered.push(id);
                }
            } else if let Err(error) = tx.finalize_committed_transaction() {
                report.failures.push(format!(
                    "Committed transaction {} needs backup cleanup: {}",
                    tx.id, error
                ));
            }
        }
        Ok(report)
    }

    fn backup_paths(&self) -> Vec<PathBuf> {
        self.steps
            .iter()
            .filter_map(|step| match step {
                TransactionStep::Backup { backup_path, .. } => Some(backup_path.clone()),
                _ => None,
            })
            .collect()
    }

    fn finalize_committed_transaction(&self) -> io::Result<()> {
        for backup_path in self.backup_paths() {
            if path_exists(&backup_path) {
                remove_path(&backup_path)?;
            }
        }
        if path_exists(&self.journal_path) {
            fs::remove_file(&self.journal_path)?;
        }
        Ok(())
    }
}

fn path_exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn remove_path(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_dir() && !metadata.file_type().is_symlink() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn rollback_step_name(step: &TransactionStep) -> &'static str {
    match step {
        TransactionStep::Download { .. } => "download cleanup",
        TransactionStep::Extract { .. } => "extraction cleanup",
        TransactionStep::CreateDir { .. } => "directory cleanup",
        TransactionStep::Move { .. } => "staged move cleanup",
        TransactionStep::Backup { .. } => "backup restoration",
        TransactionStep::VerifyChecksum { .. } => "checksum verification",
    }
}

fn rollback_guidance(failures: &[String]) -> &'static str {
    if failures
        .iter()
        .any(|failure| failure.contains("No space left"))
    {
        "Free disk space, then rerun ii so it can recover the retained journal."
    } else if failures
        .iter()
        .any(|failure| failure.contains("Permission denied"))
    {
        "Check ownership and permissions for the affected ii-managed path, then rerun ii."
    } else {
        "Inspect the listed paths and rerun ii after correcting the filesystem error."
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

        tx.add_step(TransactionStep::CreateDir {
            path: PathBuf::from("/tmp/test"),
        })
        .unwrap();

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
            target: action_file.clone(),
        })
        .unwrap();

        assert!(action_file.exists());

        tx.rollback().unwrap();

        assert!(!action_file.exists(), "File should be deleted on rollback");
        assert!(
            !journal_dir.join("test-tx-2.json").exists(),
            "Journal should be deleted"
        );
    }

    #[test]
    fn backup_rollback_restores_replaced_tree() {
        let temp_dir = Builder::new().prefix("ii-test-journal").tempdir().unwrap();
        let original = temp_dir.path().join("app");
        let staged = temp_dir.path().join("staged");
        let backup = temp_dir.path().join("app.backup");
        fs::create_dir_all(&original).unwrap();
        fs::write(original.join("version"), "old").unwrap();
        fs::create_dir_all(&staged).unwrap();
        fs::write(staged.join("version"), "new").unwrap();

        let mut tx = Transaction::new("replace-app", temp_dir.path()).unwrap();
        assert!(tx.backup_existing(&original, &backup).unwrap());
        tx.move_path(&staged, &original).unwrap();

        tx.rollback().unwrap();

        assert_eq!(fs::read_to_string(original.join("version")).unwrap(), "old");
        assert!(!backup.exists());
        assert!(!tx.journal_path.exists());
    }

    #[test]
    fn recovery_restores_interrupted_replacement() {
        let temp_dir = Builder::new().prefix("ii-test-journal").tempdir().unwrap();
        let original = temp_dir.path().join("app");
        let staged = temp_dir.path().join("staged");
        let backup = temp_dir.path().join("app.backup");
        fs::create_dir_all(&original).unwrap();
        fs::write(original.join("version"), "old").unwrap();
        fs::create_dir_all(&staged).unwrap();
        fs::write(staged.join("version"), "new").unwrap();

        let mut tx = Transaction::new("interrupted-replace", temp_dir.path()).unwrap();
        tx.backup_existing(&original, &backup).unwrap();
        tx.move_path(&staged, &original).unwrap();
        drop(tx);

        let recovered = Transaction::recover_pending(temp_dir.path()).unwrap();

        assert_eq!(recovered.recovered, vec!["interrupted-replace"]);
        assert!(recovered.failures.is_empty());
        assert_eq!(fs::read_to_string(original.join("version")).unwrap(), "old");
        assert!(!backup.exists());
    }

    #[test]
    fn recovery_skips_corrupt_journal_and_recovers_other_transactions() {
        let temp_dir = Builder::new().prefix("ii-test-journal").tempdir().unwrap();
        let downloaded = temp_dir.path().join("downloaded.tar.gz");
        fs::write(&downloaded, "partial download").unwrap();
        let mut tx = Transaction::new("recoverable", temp_dir.path()).unwrap();
        tx.add_step(TransactionStep::Download {
            url: "https://example.com/downloaded.tar.gz".to_string(),
            target: downloaded.clone(),
        })
        .unwrap();
        drop(tx);
        let corrupt_journal = temp_dir.path().join("corrupt.json");
        fs::write(&corrupt_journal, "{").unwrap();

        let report = Transaction::recover_pending(temp_dir.path()).unwrap();

        assert_eq!(report.recovered, vec!["recoverable"]);
        assert_eq!(report.failures.len(), 1);
        assert!(corrupt_journal.exists());
        assert!(!downloaded.exists());
    }
}

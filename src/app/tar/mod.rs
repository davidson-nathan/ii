use std::path::PathBuf;

use thiserror::Error;

use crate::core::errors::IiError;

pub mod cleanup;
pub(crate) mod common;
pub mod downloader;
pub mod installer;
pub mod output;

pub mod runner;
pub mod slot_manager;
pub mod undo;
pub mod update;
pub mod verifier;

// Public API for tar installation
pub mod install;

// Re-export the install function for easier access
pub use install::install;

#[derive(Debug, Error)]
pub enum TarInstallError {
    #[error("tar install failed: {0}")]
    Install(String),
    #[error("checksum verification failed: {0}")]
    Checksum(String),
    #[error("invalid tar package metadata: {0}")]
    InvalidMetadata(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    // A display-only wrapper keeps the wrapped error in the source chain.
    #[error("{0}")]
    Ii(#[from] IiError),
}

pub type TarInstallResult<T> = std::result::Result<T, TarInstallError>;

#[derive(Debug, Clone)]
pub struct TarInstallConfig {
    pub package: String,
    pub version: String,
    pub slot: String,
    pub source_url: String,
    pub checksum: Option<String>,
    pub checksum_url: Option<String>,
    pub install_root: PathBuf,
    pub bin_dir: PathBuf,
    pub set_default: bool,
}

// Re-export undo handler
pub use undo::TarUndoHandler;

// Re-export output types
pub use output::{TarInstallSummary, TarOutput};

// Re-export update functions
pub use update::{list_installed_tar_packages, reinstall_tar_package, update_tar_package};

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    #[test]
    fn error_messages_and_sources_are_preserved() {
        for (error, expected) in [
            (
                TarInstallError::Install("x".into()),
                "tar install failed: x",
            ),
            (
                TarInstallError::Checksum("x".into()),
                "checksum verification failed: x",
            ),
            (
                TarInstallError::InvalidMetadata("x".into()),
                "invalid tar package metadata: x",
            ),
        ] {
            assert_eq!(error.to_string(), expected);
            assert!(error.source().is_none());
        }

        let io: TarInstallError = std::io::Error::other("x").into();
        assert_eq!(io.to_string(), "io error: x");
        assert!(io.source().unwrap().is::<std::io::Error>());

        let database: TarInstallError = rusqlite::Error::InvalidQuery.into();
        assert_eq!(
            database.to_string(),
            "database error: Query is not read-only"
        );
        assert!(database.source().unwrap().is::<rusqlite::Error>());

        let inner = IiError::security("bad", "ctx");
        let wrapped: TarInstallError = inner.into();
        assert_eq!(
            wrapped.to_string(),
            "Security Violation: bad (Context: ctx)"
        );
        assert!(wrapped.source().unwrap().is::<IiError>());
    }
}

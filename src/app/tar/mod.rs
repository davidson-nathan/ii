use std::error::Error as StdError;
use std::fmt;
use std::path::PathBuf;

use crate::core::errors::IiError;

pub mod cleanup;
pub(crate) mod common;
pub mod downloader;
pub mod installer;
pub mod output;
pub mod registry;
pub mod runner;
pub mod slot_manager;
pub mod undo;
pub mod update;
pub mod verifier;

// Public API for tar installation
pub mod install;

// Re-export the install function for easier access
pub use install::install;

#[derive(Debug)]
pub enum TarInstallError {
    Install(String),
    Checksum(String),
    InvalidMetadata(String),
    Io(std::io::Error),
    Database(rusqlite::Error),
    Ii(IiError),
}

impl fmt::Display for TarInstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TarInstallError::Install(msg) => write!(f, "tar install failed: {}", msg),
            TarInstallError::Checksum(msg) => {
                write!(f, "checksum verification failed: {}", msg)
            }
            TarInstallError::InvalidMetadata(msg) => {
                write!(f, "invalid tar package metadata: {}", msg)
            }
            TarInstallError::Io(e) => write!(f, "io error: {}", e),
            TarInstallError::Database(e) => write!(f, "database error: {}", e),
            TarInstallError::Ii(e) => write!(f, "{}", e),
        }
    }
}

impl StdError for TarInstallError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            TarInstallError::Io(e) => Some(e),
            TarInstallError::Database(e) => Some(e),
            TarInstallError::Ii(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for TarInstallError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for TarInstallError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

impl From<IiError> for TarInstallError {
    fn from(error: IiError) -> Self {
        Self::Ii(error)
    }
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

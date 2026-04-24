use std::path::PathBuf;

use thiserror::Error;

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
    #[error(transparent)]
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

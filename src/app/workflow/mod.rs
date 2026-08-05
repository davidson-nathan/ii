//! Workflow orchestration for all CLI operations
//!
//! This module provides high-level workflow orchestration for package operations,
//! delegating to package-specific modules for actual implementation.

pub mod install;
pub mod redo;
pub mod refresh;
pub mod remove;
pub mod search;
pub mod undo;
pub mod update;
pub mod update_operation;

// Re-export all public workflow functions
pub use install::{install, InstallOptions};
pub use redo::redo;
pub use refresh::{refresh, RefreshOutput, RefreshRepositoryStatus, RefreshSummary};
pub use remove::{purge, remove, RemoveOutput, RemovePackageEntry, RemoveSummary};
pub use search::{SearchOutput, SearchResultEntry};
pub use undo::undo;
pub use update::{
    build_update_request, update, PackageTarget, UpdateKind, UpdateMode, UpdateOutput,
    UpdatePackage, UpdateRequest, UpdateScope, UpdateSummary,
};
pub use update_operation::{Owner, SourceOperation, SourceResult, UpdateOperation, UpdateOutcome};

// Domain source classification (re-exported for existing call sites)
pub use crate::core::source::{detect_package_source, parse_cross_package_prefix};

/// Safely check if the current process is running as root
pub fn is_running_as_root() -> bool {
    crate::security::Security::is_root()
}

//! Native package management module.
//!
//! This module provides functionality for managing native packages through
//! the system's package manager (apt, pacman, dnf, etc.). It handles
//! installation, removal, and repository management for distribution-specific
//! package managers.

mod install;
mod output;
mod remove;
mod repos;
mod types;
mod undo;

// Re-export public types from types module
pub use types::{NativeInstallOptions, NativeInstallResult};

// Re-export public functions from install module
pub use install::install_native_packages;

// Re-export public functions from remove module
pub use remove::remove_native_packages;

// Re-export public types from repos module
pub use repos::{
    add_native_repo, list_native_repos, remove_native_repo, repo_management_description,
    NativeRepoInfo, NativeRepoManager,
};

// Re-export public types from undo module
pub use undo::NativeUndoHandler;

// Re-export public types from output module
pub use output::{NativeInstallSummary, NativeOutput};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_re_exports_are_accessible() {
        // Verify that key types are accessible
        let _options = NativeInstallOptions::new();
        let _result = NativeInstallResult::success("test".to_string());
        let _manager = NativeRepoManager::new().expect("Failed to create NativeRepoManager");
    }
}

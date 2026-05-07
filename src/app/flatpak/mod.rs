//! Flatpak package management module.
//!
//! This module provides functionality for managing Flatpak packages through
//! the flatpak command-line tool. It handles installation, removal, and
//! output formatting for Flatpak applications.

mod install;
mod output;
mod remove;
mod types;
mod undo;

// Re-export public types from types module
pub use types::{FlatpakInstallOptions, FlatpakInstallResult};

// Re-export public functions from install module
pub use install::install_flatpak_packages;

// Re-export public functions from remove module
pub use remove::remove_flatpak_packages;

// Re-export public types from undo module
pub use undo::FlatpakUndoHandler;

// Re-export public types from output module
pub use output::{FlatpakInstallSummary, FlatpakOutput};

#[cfg(test)]
mod tests {}

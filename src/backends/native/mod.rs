//! Native package manager backend
//!
//! This module provides backward compatibility by re-exporting the CLI backend.
//! In the future, this will facade between CLI and native library backends.

pub mod detect;

// Re-export CLI backend for backward compatibility
#[cfg(feature = "cli")]
pub use crate::backends::cli::PackageManagerExecutor;

// Ensure at least one backend is enabled
#[cfg(not(any(
    feature = "cli",
    feature = "alpm",
    feature = "dpkg",
    feature = "rpm",
    feature = "flatpak"
)))]
compile_error!("At least one backend feature must be enabled (cli, alpm, dpkg, rpm, or flatpak)");

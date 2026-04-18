//! CLI-based package manager backend
//!
//! This module provides package manager execution through shell commands.
//! This is the default backend and requires no native library dependencies.

#![cfg(feature = "cli")]

// Re-export detect module from native (shared functionality)
pub use crate::backends::native::detect;

pub mod executor;

/// Output capture module - Parse CLI output for structured display
#[cfg(feature = "output-capture")]
pub mod output_capture;

pub use executor::PackageManagerExecutor;

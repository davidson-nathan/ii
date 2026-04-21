//! Shared application output components.
//!
//! This module provides output formatters for truly package-agnostic operations
//! like search, refresh, remove, and update that are used across multiple package types.

pub mod capture;
pub mod refresh;
pub mod remove;
pub mod search;
pub mod update;

#[cfg(feature = "output-capture")]
pub use capture::format_parsed_output;
pub use capture::OutputFormatter;

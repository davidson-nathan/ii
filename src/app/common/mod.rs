//! Common utility modules (truly package-agnostic).
//!
//! This module contains utility functions that are used across multiple
//! package types but are not specific to any particular package format.

pub mod cleanup;
pub mod conflict;
pub mod refresher;
pub mod resolver;
pub mod slots;
pub mod updater;

// Re-export commonly used utilities
pub use slots::SlotManager;

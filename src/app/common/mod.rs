//! Common utility modules (truly package-agnostic).
//!
//! This module contains utility functions that are used across multiple
//! package types but are not specific to any particular package format.

pub mod cleanup;
pub mod conflict;
pub mod desktop;
pub mod elf_arch;
pub mod output_capture;
pub mod pm_locks;
pub mod refresher;
pub mod resolver;
pub mod sandbox_fix;
pub mod service_detect;
pub mod slots;
pub mod undo_handler;
pub mod updater;

// Re-export commonly used utilities
pub use slots::SlotManager;
pub use undo_handler::UndoHandler;

#[cfg(feature = "output-capture")]
pub use output_capture::format_parsed_output;
pub use output_capture::OutputFormatter;

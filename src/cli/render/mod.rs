//! Render Module
//!
//! This module provides rendering components for professional output:
//! - Template: Adaptive templates that show sections only when data is available
//! - Table: Professional table rendering with fixed-width columns
//! - Progress: Pacman-style progress bars with speed and ETA
//! - Transaction: Transaction summary display

pub mod history;
pub mod non_native;
pub mod progress;
pub mod table;
pub mod template;
pub mod transaction;

// Re-export main types for convenience
pub use non_native::{
    format_batch_tally, format_install_operation, format_install_result, format_phase,
    format_remove_operation, format_remove_result, phase, print_batch_tally,
    print_install_operation, print_install_result, print_remove_operation, print_remove_result,
    InstallOperation, OpPhase, RemoveOperation,
};
pub use progress::{BarStyle, HybridProgress, PacmanProgress, ProgressConfig};
pub use table::{Alignment, Cell, CellColor, Column, Row, Table};
pub use template::{DepInfo, Template, TemplateSection};
pub use transaction::{PackageInfo, TransactionDisplay, TransactionSummary, UpgradeInfo};

/// Verbosity levels
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verbosity {
    Quiet,
    #[default]
    Normal,
    Verbose,
    Debug,
}

/// Helper to print based on verbosity
pub struct Console {
    verbosity: Verbosity,
}

impl Console {
    pub fn new(verbosity: Verbosity) -> Self {
        Self { verbosity }
    }

    pub fn log(&self, msg: &str) {
        if self.verbosity >= Verbosity::Normal {
            println!("{}", msg);
        }
    }

    pub fn verbose(&self, msg: &str) {
        if self.verbosity >= Verbosity::Verbose {
            println!("[VERBOSE] {}", msg);
        }
    }

    pub fn debug(&self, msg: &str) {
        if self.verbosity >= Verbosity::Debug {
            println!("[DEBUG] {}", msg);
        }
    }
}

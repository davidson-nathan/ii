//! Version command handler

use crate::cli::output::Output;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Show version information
pub fn cmd_version() {
    let out = Output::new();
    out.print(format!("ii v{} - Install It", VERSION));
    out.print("Universal Package Manager");
}

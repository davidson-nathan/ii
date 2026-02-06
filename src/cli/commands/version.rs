//! Version command handler

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Show version information
pub fn cmd_version() {
    println!("ii v{} - Install It", VERSION);
    println!("Universal Package Manager");
}

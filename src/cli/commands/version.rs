//! Version command handler

use crate::cli::output::Output;

use crate::ii_version::VERSION;

/// Show version information
pub fn cmd_version() {
    let out = Output::new();
    out.print(format!("ii {} - Install It", VERSION));
    out.print("Universal Package Manager");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_version_function_exists() {
        let _ = cmd_version;
    }

    #[test]
    fn test_version_constant() {
        assert!(!VERSION.is_empty());
    }
}

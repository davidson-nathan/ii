//! Version command handler

use crate::cli::output::Output;

// Import version from generated module
#[allow(unused_imports)]
use crate::ii_version::{BUILD_DATE, COMMIT, NUMERIC_VERSION, VERSION};

/// Show version information
pub fn cmd_version() {
    let out = Output::new();
    out.print(format!("ii v{} - Install It", VERSION));
    out.print("Universal Package Manager");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_version_function_exists() {
        // Just verify the function exists
        let _ = cmd_version;
    }

    #[test]
    fn test_version_constant() {
        // Verify version constant is set
        assert!(!VERSION.is_empty());
    }
}

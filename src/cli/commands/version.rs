//! Version command handler

use crate::cli::output::Output;

use crate::ii_version::{BUILDDATE, COMMIT, VERSION};

/// Show version information
pub fn cmd_version() {
    let out = Output::new();
    out.print(format!("ii {} - Install It", VERSION));
    out.print(format!("commit: {}", COMMIT));
    out.print(format!("built:  {}", BUILDDATE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_constant() {
        assert!(!VERSION.is_empty());
    }
}

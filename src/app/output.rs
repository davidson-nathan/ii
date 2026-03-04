//! Unified Output Formatter
//!
//! This module converts parsed package manager output to ii's unified format,
//! applying adaptive templates and theme styling.
//!
//! **DISABLED BY DEFAULT** - This module is not compiled unless the
//! `output-capture` feature is explicitly enabled.
//!
//! This code is kept for reference and testing. The primary approach
//! for native package manager integration is Phase 2B (Native Library Bindings).

#[cfg(feature = "output-capture")]
mod imp {
    use crate::backends::native::output_capture::{OutputParser, ParsedOutput};
    use crate::cli::output::{Output, Verbosity};
    use crate::cli::render::template::Template;
    use crate::cli::render::transaction::TransactionDisplay;

    /// Output formatter for converting parsed data to unified output
    pub struct OutputFormatter {
        output: Output,
        show_raw_on_failure: bool,
    }

    impl OutputFormatter {
        /// Create a new output formatter
        pub fn new() -> Self {
            Self {
                output: Output::new(),
                show_raw_on_failure: true,
            }
        }

        /// Create with specific verbosity
        pub fn with_verbosity(verbosity: Verbosity) -> Self {
            Self {
                output: Output::with_verbosity(verbosity),
                show_raw_on_failure: true,
            }
        }

        /// Set whether to show raw output on parse failure
        pub fn show_raw_on_failure(mut self, show: bool) -> Self {
            self.show_raw_on_failure = show;
            self
        }

        /// Format a transaction summary
        pub fn format_transaction(&self, parsed: &ParsedOutput) -> String {
            if !parsed.parsed && self.show_raw_on_failure {
                // Fallback to raw output
                return format!("(raw output)\n{}", parsed.raw_output);
            }

            // Convert to transaction display
            let display = parsed.to_transaction_display();
            display.render()
        }

        /// Format a search result
        pub fn format_search(&self, parsed: &ParsedOutput) -> String {
            if !parsed.parsed && self.show_raw_on_failure {
                return parsed.raw_output.clone();
            }

            // For search, just return the raw output formatted
            parsed.raw_output.clone()
        }

        /// Format with adaptive template
        pub fn format_with_template(&self, parsed: &ParsedOutput) -> String {
            if !parsed.parsed && self.show_raw_on_failure {
                return parsed.raw_output.clone();
            }

            let mut output = String::new();

            // Add transaction summary
            let display = parsed.to_transaction_display();
            output.push_str(&display.render());

            // Add template sections if present
            let template = parsed.to_template();
            let template_output = template.render();
            if !template_output.is_empty() {
                output.push('\n');
                output.push_str(&template_output);
            }

            // Add warnings if present
            if !parsed.warnings.is_empty() {
                output.push_str("\nWarnings:\n");
                for warning in &parsed.warnings {
                    output.push_str(&format!("  {}\n", warning));
                }
            }

            output
        }

        /// Print formatted transaction
        pub fn print_transaction(&self, parsed: &ParsedOutput) {
            let formatted = self.format_transaction(parsed);
            print!("{}", formatted);
        }

        /// Print formatted search result
        pub fn print_search(&self, parsed: &ParsedOutput) {
            let formatted = self.format_search(parsed);
            print!("{}", formatted);
        }

        /// Print with adaptive template
        pub fn print_with_template(&self, parsed: &ParsedOutput) {
            let formatted = self.format_with_template(parsed);
            print!("{}", formatted);
        }

        /// Get the underlying output reference
        pub fn output(&self) -> &Output {
            &self.output
        }
    }

    impl Default for OutputFormatter {
        fn default() -> Self {
            Self::new()
        }
    }

    /// Format parsed output using a parser
    pub fn format_parsed_output(
        parser: &dyn OutputParser,
        output: &str,
        operation: crate::backends::native::output_capture::PackageOperation,
    ) -> ParsedOutput {
        use crate::backends::native::output_capture::PackageOperation;

        match operation {
            PackageOperation::Install => parser.parse_install(output),
            PackageOperation::Remove => parser.parse_remove(output),
            PackageOperation::Upgrade => parser.parse_upgrade(output),
            PackageOperation::Refresh => parser.parse_refresh(output),
            PackageOperation::Search => parser.parse_search(output),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::backends::native::output_capture::{PacmanParser, ParsedOutput};
        use crate::cli::render::transaction::PackageInfo;

        #[test]
        fn test_format_transaction_empty() {
            let formatter = OutputFormatter::new();
            let parsed = ParsedOutput::new();
            let output = formatter.format_transaction(&parsed);
            assert!(output.contains("raw output") || output.is_empty());
        }

        #[test]
        fn test_format_transaction_with_installs() {
            let formatter = OutputFormatter::new();
            let mut parsed = ParsedOutput::new();
            parsed.parsed = true;
            parsed
                .installs
                .push(PackageInfo::new("vim", "9.0.0").with_size(1_000_000));

            let output = formatter.format_transaction(&parsed);
            assert!(output.contains("vim"));
        }

        #[test]
        fn test_format_with_template() {
            let formatter = OutputFormatter::new();
            let mut parsed = ParsedOutput::new();
            parsed.parsed = true;
            parsed.installs.push(PackageInfo::new("vim", "9.0.0"));

            let output = formatter.format_with_template(&parsed);
            assert!(output.contains("vim"));
        }

        #[test]
        fn test_raw_output_fallback() {
            let formatter = OutputFormatter::new().show_raw_on_failure(true);
            let parsed = ParsedOutput::raw("Some raw output");

            let output = formatter.format_transaction(&parsed);
            assert!(output.contains("raw output"));
        }

        #[test]
        fn test_format_search() {
            let formatter = OutputFormatter::new();
            let mut parsed = ParsedOutput::new();
            parsed.raw_output = "vim 9.0.0 - Vi IMproved".to_string();

            let output = formatter.format_search(&parsed);
            assert!(output.contains("vim"));
        }
    }
}

/// Stub when output-capture feature is not enabled
#[cfg(not(feature = "output-capture"))]
mod stubs {
    /// Stub output formatter when output-capture is disabled
    pub struct OutputFormatter;

    impl OutputFormatter {
        #[allow(dead_code)]
        pub fn new() -> Self {
            Self
        }
    }

    impl Default for OutputFormatter {
        fn default() -> Self {
            Self
        }
    }

    #[allow(dead_code)]
    pub fn format_parsed_output(
        _parser: &dyn std::any::Any,
        _output: &str,
        _operation: i32,
    ) -> Result<String, String> {
        Err("output-capture feature not enabled".to_string())
    }
}

// Re-export the appropriate implementation
#[cfg(feature = "output-capture")]
pub use imp::OutputFormatter;

#[cfg(feature = "output-capture")]
pub use imp::format_parsed_output;

#[cfg(not(feature = "output-capture"))]
pub use stubs::OutputFormatter;

//! Operation stage tracker
//!
//! Tracks and displays operation stages (resolving, downloading, checking, installing)
//! with progress information.

use std::fmt;

/// Operation stages for package management
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OperationStage {
    /// Resolving dependencies
    ResolvingDependencies,
    /// Downloading packages
    DownloadingPackages,
    /// Checking package integrity
    CheckingIntegrity,
    /// Installing packages
    InstallingPackages,
    /// Cleaning up
    CleaningUp,
    /// Complete
    Complete,
}

impl OperationStage {
    /// Get all stages in order
    pub fn all() -> Vec<OperationStage> {
        vec![
            OperationStage::ResolvingDependencies,
            OperationStage::DownloadingPackages,
            OperationStage::CheckingIntegrity,
            OperationStage::InstallingPackages,
            OperationStage::CleaningUp,
        ]
    }

    /// Get the display message for this stage
    pub fn message(&self) -> &'static str {
        match self {
            OperationStage::ResolvingDependencies => "resolving dependencies...",
            OperationStage::DownloadingPackages => "downloading packages...",
            OperationStage::CheckingIntegrity => "checking package integrity...",
            OperationStage::InstallingPackages => "installing packages...",
            OperationStage::CleaningUp => "cleaning up...",
            OperationStage::Complete => "complete",
        }
    }

    /// Get the short prefix for this stage
    pub fn prefix(&self) -> &'static str {
        match self {
            OperationStage::ResolvingDependencies => "::",
            OperationStage::DownloadingPackages => "::",
            OperationStage::CheckingIntegrity => "::",
            OperationStage::InstallingPackages => "::",
            OperationStage::CleaningUp => "::",
            OperationStage::Complete => "::",
        }
    }

    /// Format the stage message with colors
    pub fn format_message(&self, use_colors: bool) -> String {
        let prefix = self.prefix();
        let message = self.message();

        if use_colors {
            format!(
                "{} {}{}{}",
                crate::infra::ansi::Color::LightCyan.escape_code(),
                prefix,
                message,
                crate::infra::ansi::Color::Reset.escape_code()
            )
        } else {
            format!("{} {}", prefix, message)
        }
    }
}

impl fmt::Display for OperationStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message())
    }
}

/// Stage tracker for multi-stage operations
pub struct StageTracker {
    stages: Vec<OperationStage>,
    current_index: usize,
    use_colors: bool,
}

impl StageTracker {
    /// Create a new stage tracker with the given stages
    pub fn new(stages: Vec<OperationStage>) -> Self {
        Self {
            stages,
            current_index: 0,
            use_colors: true,
        }
    }

    /// Create with color support
    pub fn with_colors(use_colors: bool) -> Self {
        Self {
            use_colors,
            ..Self::default()
        }
    }

    /// Get the current stage
    pub fn current(&self) -> OperationStage {
        if self.current_index < self.stages.len() {
            self.stages[self.current_index]
        } else {
            OperationStage::Complete
        }
    }

    /// Get the current stage index
    pub fn current_index(&self) -> usize {
        self.current_index
    }

    /// Get the total number of stages
    pub fn total_stages(&self) -> usize {
        self.stages.len()
    }

    /// Get the current stage message
    pub fn current_message(&self) -> String {
        self.current().format_message(self.use_colors)
    }

    /// Get all stages
    pub fn stages(&self) -> &[OperationStage] {
        &self.stages
    }

    /// Check if the current stage is complete
    pub fn is_complete(&self) -> bool {
        self.current_index >= self.stages.len()
    }

    /// Advance to the next stage
    pub fn advance(&mut self) -> Option<OperationStage> {
        if self.current_index < self.stages.len() {
            let stage = self.stages[self.current_index];
            self.current_index += 1;
            Some(stage)
        } else {
            None
        }
    }

    /// Set the current stage by index
    pub fn set_stage(&mut self, index: usize) {
        self.current_index = index.min(self.stages.len());
    }

    /// Set the current stage by stage type
    pub fn set_stage_type(&mut self, stage: OperationStage) {
        if let Some(index) = self.stages.iter().position(|&s| s == stage) {
            self.current_index = index;
        }
    }

    /// Reset to the first stage
    pub fn reset(&mut self) {
        self.current_index = 0;
    }

    /// Get the progress percentage (0-100) based on stages
    pub fn progress(&self) -> u8 {
        if self.stages.is_empty() {
            return 0;
        }
        ((self.current_index as f64 / self.stages.len() as f64) * 100.0) as u8
    }

    /// Enable or disable colors
    pub fn set_colors(&mut self, use_colors: bool) {
        self.use_colors = use_colors;
    }

    /// Print the current stage message
    pub fn print_current(&self) {
        println!("{}", self.current_message());
    }

    /// Print a message for the current stage
    pub fn print(&self, message: &str) {
        if self.use_colors {
            println!(
                "{} {}{}{}",
                crate::infra::ansi::Color::LightCyan.escape_code(),
                self.current().prefix(),
                message,
                crate::infra::ansi::Color::Reset.escape_code()
            );
        } else {
            println!("{} {}", self.current().prefix(), message);
        }
    }

    /// Print an error message
    pub fn print_error(&self, message: &str) {
        if self.use_colors {
            println!(
                "{} {}error: {}{}{}",
                crate::infra::ansi::Color::LightCyan.escape_code(),
                self.current().prefix(),
                crate::infra::ansi::Color::Red.escape_code(),
                message,
                crate::infra::ansi::Color::Reset.escape_code()
            );
        } else {
            println!("{} error: {}", self.current().prefix(), message);
        }
    }

    /// Print a warning message
    pub fn print_warning(&self, message: &str) {
        if self.use_colors {
            println!(
                "{} {}warning: {}{}{}",
                crate::infra::ansi::Color::LightCyan.escape_code(),
                self.current().prefix(),
                crate::infra::ansi::Color::Yellow.escape_code(),
                message,
                crate::infra::ansi::Color::Reset.escape_code()
            );
        } else {
            println!("{} warning: {}", self.current().prefix(), message);
        }
    }

    /// Print a success message
    pub fn print_success(&self, message: &str) {
        if self.use_colors {
            println!(
                "{} {}{}{}{}",
                crate::infra::ansi::Color::LightCyan.escape_code(),
                self.current().prefix(),
                crate::infra::ansi::Color::Green.escape_code(),
                message,
                crate::infra::ansi::Color::Reset.escape_code()
            );
        } else {
            println!("{} {}", self.current().prefix(), message);
        }
    }
}

impl Default for StageTracker {
    fn default() -> Self {
        Self::new(OperationStage::all())
    }
}

/// Iterator over stages
impl IntoIterator for StageTracker {
    type Item = OperationStage;
    type IntoIter = std::vec::IntoIter<OperationStage>;

    fn into_iter(self) -> Self::IntoIter {
        self.stages.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_operation_stage() {
        assert_eq!(
            OperationStage::ResolvingDependencies.message(),
            "resolving dependencies..."
        );
        assert_eq!(OperationStage::DownloadingPackages.prefix(), "::");
    }

    #[test]
    fn test_stage_tracker() {
        let mut tracker = StageTracker::default();

        assert_eq!(tracker.current(), OperationStage::ResolvingDependencies);
        assert_eq!(tracker.current_index(), 0);
        assert_eq!(tracker.total_stages(), 5);
        assert!(!tracker.is_complete());

        tracker.advance();
        assert_eq!(tracker.current(), OperationStage::DownloadingPackages);
        assert_eq!(tracker.current_index(), 1);

        tracker.set_stage_type(OperationStage::InstallingPackages);
        assert_eq!(tracker.current(), OperationStage::InstallingPackages);

        tracker.reset();
        assert_eq!(tracker.current(), OperationStage::ResolvingDependencies);
    }

    #[test]
    fn test_stage_tracker_progress() {
        let mut tracker = StageTracker::default();

        assert_eq!(tracker.progress(), 0);

        tracker.advance();
        assert_eq!(tracker.progress(), 20); // 1/5 = 20%

        tracker.advance();
        assert_eq!(tracker.progress(), 40); // 2/5 = 40%
    }
}

//! Output formatter for repository refresh operations.

use crate::cli::output::Output;

#[derive(Debug, Clone, Default)]
pub struct RefreshRepositoryStatus {
    pub name: String,
    pub refreshed: bool,
    pub cached: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RefreshSummary {
    pub total: usize,
    pub refreshed: usize,
    pub cached: usize,
    pub errors: usize,
}

pub struct RefreshOutput {
    output: Output,
}

impl RefreshOutput {
    pub fn new() -> Self {
        Self {
            output: Output::new(),
        }
    }

    pub fn show_repository_refresh(&self, repo_name: &str) {
        self.output
            .section_header(&format!("Refreshing repository: {}", repo_name));
    }

    pub fn show_progress(
        &self,
        repo_name: &str,
        downloaded: u64,
        total: u64,
        speed: Option<&str>,
        eta: Option<&str>,
    ) {
        self.output
            .progress_line(repo_name, downloaded, total, speed, eta);
    }

    pub fn show_status(&self, status: &RefreshRepositoryStatus) {
        if let Some(error) = &status.error {
            self.output
                .error(format!("{} ... FAILED: {}", status.name, error));
            return;
        }

        if status.cached {
            self.output.print(format!("{} ... CACHED", status.name));
            return;
        }

        if status.refreshed {
            self.output.print(format!("{} ... OK", status.name));
            return;
        }

        self.output.warning(format!("{} ... SKIPPED", status.name));
    }

    pub fn show_summary(&self, summary: &RefreshSummary) {
        self.output.blank();
        self.output.section_header("Database refresh complete.");
        self.output
            .print(format!("Total repositories: {}", summary.total));
        self.output
            .print(format!("Updated:            {}", summary.refreshed));
        self.output
            .print(format!("Cached:             {}", summary.cached));
        self.output
            .print(format!("Errors:             {}", summary.errors));
    }
}

impl Default for RefreshOutput {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_summary_defaults_to_zero() {
        let summary = RefreshSummary::default();
        assert_eq!(summary.total, 0);
        assert_eq!(summary.refreshed, 0);
        assert_eq!(summary.cached, 0);
        assert_eq!(summary.errors, 0);
    }

    #[test]
    fn refresh_status_defaults_to_no_flags() {
        let status = RefreshRepositoryStatus::default();
        assert!(!status.refreshed);
        assert!(!status.cached);
        assert!(status.error.is_none());
    }
}

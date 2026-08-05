//! Typed update execution operation and source-aware outcome reporting.

use super::update::{PackageTarget, UpdateKind, UpdateMode};
use crate::cli::output::{Column, Output, Row, Table};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Ii,
    NativePm,
    Flatpak,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceOperation {
    pub kind: UpdateKind,
    pub targets: Vec<PackageTarget>,
    pub owner: Owner,
    pub requires_root: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateOperation {
    pub groups: Vec<SourceOperation>,
    pub mode: UpdateMode,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceResult {
    /// Packages successfully updated in apply mode.
    pub updated: usize,
    /// Packages with an available update discovered in check mode.
    pub pending: usize,
    /// Packages examined and already up to date.
    pub unchanged: usize,
    pub skipped: usize,
    pub failed: usize,
    /// Whole-source run (native system or flatpak all) where a package count
    /// is not available; render a label instead of a number.
    pub whole_source: bool,
    pub error: Option<String>,
}

/// Build a source result from an apply/check count and operation shape.
///
/// Pure helper so check-mode bucketing and whole-source labeling stay unit-testable.
pub fn source_result_from_count(
    mode: UpdateMode,
    count: usize,
    whole_source_group: bool,
) -> SourceResult {
    let whole_source = whole_source_group && mode == UpdateMode::Apply;
    SourceResult {
        updated: if mode == UpdateMode::Apply && !whole_source {
            count
        } else {
            0
        },
        pending: if mode == UpdateMode::CheckOnly {
            count
        } else {
            0
        },
        whole_source,
        ..SourceResult::default()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateOutcome {
    pub by_source: BTreeMap<UpdateKind, SourceResult>,
}

impl UpdateOutcome {
    pub fn has_failures(&self) -> bool {
        self.by_source.values().any(|result| result.failed > 0)
    }

    pub fn has_successes(&self) -> bool {
        self.by_source.values().any(|result| {
            result.updated + result.pending + result.unchanged + result.skipped > 0
                || (result.whole_source && result.failed == 0 && result.error.is_none())
        })
    }

    fn updated_cell(kind: UpdateKind, result: &SourceResult) -> String {
        if result.whole_source && result.failed == 0 && result.error.is_none() {
            match kind {
                UpdateKind::Native => "system".to_string(),
                UpdateKind::Flatpak => "all".to_string(),
                _ => "all".to_string(),
            }
        } else {
            result.updated.to_string()
        }
    }

    pub fn render_summary(&self) {
        let out = Output::new();
        out.section_header("Update summary");
        let mut table = Table::new()
            .column(Column::new("Source", 10))
            .column(Column::new("Updated", 9))
            .column(Column::new("Pending", 9))
            .column(Column::new("Unchanged", 10))
            .column(Column::new("Skipped", 9))
            .column(Column::new("Failed", 8))
            .column(Column::new("Error", 30));
        for (kind, result) in &self.by_source {
            table = table.add_row(
                Row::new()
                    .cell(kind.label())
                    .cell(Self::updated_cell(*kind, result))
                    .cell(result.pending.to_string())
                    .cell(result.unchanged.to_string())
                    .cell(result.skipped.to_string())
                    .cell(result.failed.to_string())
                    .cell(result.error.as_deref().unwrap_or("")),
            );
        }
        out.table(&table);
        if self.has_failures() && self.has_successes() {
            out.warning("Partial completion: one or more update sources failed.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcome_state_distinguishes_partial_completion() {
        let mut outcome = UpdateOutcome::default();
        outcome.by_source.insert(
            UpdateKind::Git,
            SourceResult {
                updated: 1,
                ..SourceResult::default()
            },
        );
        outcome.by_source.insert(
            UpdateKind::Native,
            SourceResult {
                failed: 1,
                error: Some("failed".to_string()),
                ..SourceResult::default()
            },
        );
        assert!(outcome.has_successes());
        assert!(outcome.has_failures());
    }

    #[test]
    fn check_mode_count_goes_to_pending_not_unchanged() {
        let result = source_result_from_count(UpdateMode::CheckOnly, 3, false);
        assert_eq!(result.pending, 3);
        assert_eq!(result.updated, 0);
        assert_eq!(result.unchanged, 0);
        assert!(!result.whole_source);
    }

    #[test]
    fn apply_mode_count_goes_to_updated() {
        let result = source_result_from_count(UpdateMode::Apply, 2, false);
        assert_eq!(result.updated, 2);
        assert_eq!(result.pending, 0);
        assert!(!result.whole_source);
    }

    #[test]
    fn whole_source_apply_uses_label_not_count() {
        let result = source_result_from_count(UpdateMode::Apply, 0, true);
        assert!(result.whole_source);
        assert_eq!(result.updated, 0);
        assert_eq!(
            UpdateOutcome::updated_cell(UpdateKind::Native, &result),
            "system"
        );
        assert_eq!(
            UpdateOutcome::updated_cell(UpdateKind::Flatpak, &result),
            "all"
        );
        assert!(UpdateOutcome {
            by_source: [(UpdateKind::Native, result)].into_iter().collect(),
        }
        .has_successes());
    }
}

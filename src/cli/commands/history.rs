//! History command handlers.

use serde::Serialize;

use crate::cli::output::{Output, OutputStyle};
use crate::cli::render::history::{
    action_display_label, detail_timestamp, footer_summary, is_undoable, package_display,
    recorded_command, select_layout, short_timestamp, source_display_label, status_token,
    truncate_ellipsis, HistoryLayout, DEFAULT_LIMIT,
};
use crate::cli::render::{CellColor, Column, Row, Table};
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History, Operation};
use crate::core::source::PackageSource;
use crate::infra::terminal::stdout_width;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusFilter {
    Ok,
    Failed,
    Undone,
}

impl StatusFilter {
    fn parse(value: Option<&str>) -> Result<Option<Self>> {
        value
            .map(|value| match value {
                "ok" => Ok(Self::Ok),
                "failed" => Ok(Self::Failed),
                "undone" => Ok(Self::Undone),
                _ => Err(IiError::ValidationError(format!(
                    "Invalid status '{value}'. Expected ok, failed, or undone."
                ))),
            })
            .transpose()
    }

    fn matches(self, operation: &Operation) -> bool {
        match self {
            Self::Ok => operation.success && !operation.undone,
            Self::Failed => !operation.success,
            Self::Undone => operation.undone,
        }
    }
}

/// Stable machine-readable representation of an operation.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct HistoryJsonRecord {
    id: i64,
    timestamp: String,
    action: String,
    source: String,
    package: String,
    slot: String,
    version: Option<String>,
    success: bool,
    undone: bool,
    command: String,
}

impl From<&Operation> for HistoryJsonRecord {
    fn from(operation: &Operation) -> Self {
        Self {
            id: operation.id,
            timestamp: operation.timestamp.to_rfc3339(),
            action: operation.action.as_str().to_string(),
            source: source_display_label(&operation.source).to_string(),
            package: operation.package.clone(),
            slot: operation.slot.clone(),
            version: operation.version.clone(),
            success: operation.success,
            undone: operation.undone,
            command: recorded_command(operation),
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
struct HistoryJsonEnvelope {
    schema_version: u32,
    operations: Vec<HistoryJsonRecord>,
}

/// Serialize a stable JSON document without presentation text.
pub fn serialize_history_json(operations: &[Operation]) -> Result<String> {
    let envelope = HistoryJsonEnvelope {
        schema_version: 1,
        operations: operations.iter().map(HistoryJsonRecord::from).collect(),
    };
    serde_json::to_string(&envelope).map_err(IiError::JsonError)
}

/// Show filtered operation history.
#[allow(clippy::too_many_arguments)]
pub fn cmd_history(
    history: &History,
    limit: Option<usize>,
    package: Option<&str>,
    operation: Option<&str>,
    source: Option<&str>,
    status: Option<&str>,
    plain: bool,
    json: bool,
) -> Result<()> {
    let operation_filter = parse_action(operation)?;
    let source_filter = parse_source(source)?;
    let status_filter = StatusFilter::parse(status)?;
    let database_empty = history.count()? == 0;

    // Fetch all database-filtered rows so status filtering precedes the limit.
    let mut operations = history.list_filtered(
        Some(i64::MAX as usize),
        package,
        operation_filter,
        source_filter,
    )?;
    if let Some(status_filter) = status_filter {
        operations.retain(|operation| status_filter.matches(operation));
    }
    operations.truncate(limit.unwrap_or(DEFAULT_LIMIT));

    if json {
        let mut output = Output::new();
        output.set_style(OutputStyle::Plain);
        let mut envelope: serde_json::Value =
            serde_json::from_str(&serialize_history_json(&operations)?)?;
        for (index, op) in operations.iter().enumerate() {
            if let Some(v) = history.verification(op.id)? {
                envelope["operations"][index]["verification"] = serde_json::json!({
                    "publisher":v.verified_key_fingerprint,
                    "expected_sha256":v.expected_checksum,
                    "computed_sha256":v.computed_checksum
                });
            }
        }
        output.print(envelope.to_string());
        return Ok(());
    }

    let mut out = Output::new();
    if plain {
        out.set_style(OutputStyle::Plain);
        out.set_colors(false);
    }
    if operations.is_empty() {
        out.section_header("Transaction History");
        out.print(if database_empty {
            "No transactions recorded."
        } else {
            "No transactions match the selected filters."
        });
        return Ok(());
    }

    out.section_header("Transaction History");
    out.blank();
    let layout = if plain {
        HistoryLayout::Wide
    } else {
        select_layout(stdout_width())
    };
    let table = render_history_table(&operations, layout, plain);
    out.print(
        table
            .lines()
            .map(|line| format!("  {line}"))
            .collect::<Vec<_>>()
            .join("\n"),
    );

    if !plain {
        out.blank();
        out.print(format!("  {}", footer_summary(&operations)));
        out.blank();
        if let Some(failed) = operations
            .iter()
            .find(|op| !op.success)
            .filter(|_| out.style() == OutputStyle::Polished)
        {
            out.hint("Inspect failure", &format!("ii history show {}", failed.id));
        } else if let Some(newest) = operations.first() {
            out.hint("View details", &format!("ii history show {}", newest.id));
        }
        if let Some(undoable) = operations.iter().find(|operation| is_undoable(operation)) {
            out.hint("Undo", &format!("ii undo {}", undoable.id));
        }
        if let Some(undone) = operations.iter().find(|operation| {
            operation.undone && operation.success && operation.action.is_undoable()
        }) {
            out.hint("Redo", &format!("ii redo {}", undone.id));
        }
    }
    Ok(())
}

fn parse_action(value: Option<&str>) -> Result<Option<Action>> {
    value
        .map(|value| value.parse::<Action>())
        .transpose()
        .map_err(|error| {
            IiError::ValidationError(format!(
                "Invalid operation '{}': {error}",
                value.unwrap_or_default()
            ))
        })
}

fn parse_source(value: Option<&str>) -> Result<Option<PackageSource>> {
    value
        .map(|value| value.parse::<PackageSource>())
        .transpose()
        .map_err(|error| {
            IiError::ValidationError(format!(
                "Invalid source '{}': {error}",
                value.unwrap_or_default()
            ))
        })
}

fn render_history_table(operations: &[Operation], layout: HistoryLayout, plain: bool) -> String {
    let out = Output::new();
    let polished = !plain && out.style() == OutputStyle::Polished;
    let package_width = match layout {
        HistoryLayout::Wide => 34,
        HistoryLayout::WithoutAction => 30,
        HistoryLayout::Narrow => 24,
    };
    let mut table = Table::new()
        .use_colors(!plain)
        .column(Column::new("ID", 5).color(CellColor::Cyan))
        .column(Column::new(if polished { "When" } else { "WHEN" }, 14).color(CellColor::Dim));
    if layout == HistoryLayout::Wide {
        table = table.column(Column::new(if polished { "Action" } else { "ACTION" }, 17));
    }
    if layout != HistoryLayout::Narrow {
        table = table.column(Column::new(if polished { "Source" } else { "SOURCE" }, 10));
    }
    table = table
        .column(Column::new(if polished { "Status" } else { "STATUS" }, 10))
        .column(
            Column::new(if polished { "Package" } else { "PACKAGE" }, package_width)
                .color(CellColor::Bold),
        );
    for operation in operations {
        let (status, status_color) = status_token(operation);
        let status = if !polished {
            status
        } else if operation.undone {
            "↶ Undone"
        } else if operation.success {
            "✓ Done"
        } else {
            "× Failed"
        };
        let mut row = Row::new()
            .cell_with_color(operation.id.to_string(), CellColor::Cyan)
            .cell_with_color(short_timestamp(operation.timestamp), CellColor::Dim);
        if layout == HistoryLayout::Wide {
            row = row.cell(action_display_label(&operation.action));
        }
        if layout != HistoryLayout::Narrow {
            row = row.cell(source_display_label(&operation.source));
        }
        row = row.cell_with_color(status, status_color).cell_with_color(
            if polished {
                package_display(operation)
            } else {
                truncate_ellipsis(&package_display(operation), package_width)
            },
            CellColor::Bold,
        );
        table = table.add_row(row);
    }
    if polished {
        table
            .polished(
                &out.theme(),
                out.uses_ansi(),
                stdout_width().map(|w| w.saturating_sub(2)),
            )
            .trim_end()
            .to_string()
    } else {
        table
            .use_colors(!plain && out.uses_ansi())
            .render()
            .trim_end()
            .to_string()
    }
}

/// Show the full details of one history operation.
pub fn cmd_history_show(history: &History, id: i64, verbose: bool) -> Result<()> {
    let operation = history.get(id).map_err(|error| match error {
        IiError::DatabaseError(rusqlite::Error::QueryReturnedNoRows) => {
            IiError::InvalidOperation(format!("No history transaction with ID {id}."))
        }
        other => other,
    })?;
    let out = Output::new();
    let (status, _) = status_token(&operation);
    out.section_header(&format!("Transaction #{}: {status}", operation.id));
    out.blank();
    print_section(&out, "Operation");
    out.key_value("Action", action_display_label(&operation.action));
    out.key_value("Package", &operation.package);
    if operation.slot != "default" {
        out.key_value("Slot", &operation.slot);
    }
    if let Some(version) = &operation.version {
        out.key_value("Version", version);
    }
    out.key_value("Source", source_display_label(&operation.source));
    out.key_value("Status", status);
    out.key_value(
        "Undoable",
        if is_undoable(&operation) { "yes" } else { "no" },
    );

    out.blank();
    print_section(&out, "Execution");
    out.key_value("Recorded", detail_timestamp(operation.timestamp));
    out.key_value("Command", recorded_command(&operation));
    if let Some(evidence) = history.verification(id)? {
        if let Some(fingerprint) = evidence.verified_key_fingerprint {
            out.key_value("Verified publisher", fingerprint);
        } else if evidence.expected_checksum.is_some() {
            out.key_value("Verification", "SHA-256 only");
        } else {
            out.key_value("Verification", "No expected checksum recorded");
        }
        if let Some(expected) = evidence.expected_checksum {
            out.key_value("Expected SHA256", expected);
        }
        out.key_value("Computed SHA256", evidence.computed_checksum);
    }

    out.blank();
    print_section(&out, "Details");
    match &operation.details {
        Some(details) => match serde_json::to_string_pretty(details) {
            Ok(details) => out.print(format!("  {details}")),
            Err(_) => out.print("  Recorded details are unavailable."),
        },
        None => out.print("  No additional recorded details."),
    }

    out.blank();
    print_section(&out, "Output");
    match operation.output.as_deref() {
        Some(output) if !output.is_empty() => {
            let lines: Vec<&str> = output.lines().collect();
            let visible = if verbose {
                &lines[..]
            } else {
                &lines[lines.len().saturating_sub(20)..]
            };
            for line in visible {
                out.print(format!("  {line}"));
            }
        }
        _ => out.print("  No recorded output."),
    }

    out.blank();
    print_section(&out, "Actions");
    if is_undoable(&operation) {
        out.print(format!("  ii undo {}", operation.id));
    }
    if operation.undone && operation.success && operation.action.is_undoable() {
        out.print(format!("  ii redo {}", operation.id));
    }
    if !is_undoable(&operation) && !operation.undone {
        out.print("  No actions are available for this transaction.");
    }
    Ok(())
}

fn print_section(out: &Output, name: &str) {
    if out.style() == OutputStyle::Polished {
        out.subheader(name);
        return;
    }
    out.print(format!("  {name}"));
    out.print("  ------------------------------------------------------------");
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (tempfile::TempDir, History) {
        let dir = tempfile::TempDir::new().unwrap();
        let history = History::new(&dir.path().join("history.db")).unwrap();
        crate::core::schema::SchemaManager::initialize(&history.db).unwrap();
        (dir, history)
    }

    #[test]
    fn json_is_an_envelope_with_stable_scalar_fields() {
        let (_dir, history) = setup();
        history.record_install("bat").unwrap();
        let json = serialize_history_json(&history.list(None).unwrap()).unwrap();
        let payload: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(payload["schema_version"], 1);
        let records = payload["operations"].as_array().unwrap();
        assert!(records[0]["timestamp"].as_str().unwrap().contains('T'));
        assert_eq!(records[0]["package"], "bat");
    }

    #[test]
    fn status_filter_happens_before_limit() {
        let (_dir, history) = setup();
        history
            .record(Action::Install, "old-ok", true, None)
            .unwrap();
        history
            .record(Action::Install, "new-failed", false, None)
            .unwrap();
        let all = history
            .list_filtered(Some(i64::MAX as usize), None, None, None)
            .unwrap();
        let filtered: Vec<_> = all
            .into_iter()
            .filter(|op| StatusFilter::Failed.matches(op))
            .take(1)
            .collect();
        assert_eq!(filtered[0].package, "new-failed");
    }

    #[test]
    fn table_has_expected_headers_and_statuses() {
        let (_dir, history) = setup();
        history.record(Action::Install, "ok", true, None).unwrap();
        history
            .record(Action::Update, "failed", false, None)
            .unwrap();
        let undone_id = history.record_install("undone").unwrap();
        let undone = history.get(undone_id).unwrap();
        history.record_undo(&undone).unwrap();
        let operations = history.list(None).unwrap();
        let table = render_history_table(&operations, HistoryLayout::Wide, true);
        assert!(table.contains("ACTION"));
        assert!(table.contains("STATUS"));
        assert!(table.contains("● ok"));
        assert!(table.contains("● failed"));
        assert!(table.contains("◌ undone"));
        assert!(!table.contains("\x1b["));
    }

    #[test]
    fn show_accepts_existing_id_and_reports_missing_id_cleanly() {
        let (_dir, history) = setup();
        let id = history.record_install("bat").unwrap();
        assert!(cmd_history_show(&history, id, false).is_ok());
        let error = cmd_history_show(&history, 999, false).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Invalid operation: No history transaction with ID 999."
        );
    }
}

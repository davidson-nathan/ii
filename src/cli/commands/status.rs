//! System overview command handler.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::app::AppState;
use crate::cli::output::{Output, OutputStyle};
use crate::core::dal::sync::ConfigSync;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;

const JSON_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Serialize)]
struct StatusJson {
    schema_version: u32,
    installed_total: usize,
    installed_by_source: BTreeMap<String, usize>,
    updates_available: usize,
    last_refresh: Option<String>,
    repository_drift: DriftJson,
}

#[derive(Debug, Serialize)]
struct DriftJson {
    available: bool,
    added: usize,
    removed: usize,
    changed: usize,
    message: Option<String>,
}

/// Show system overview and health.
pub fn cmd_status(app_state: &AppState, history: &History, json: bool) -> Result<()> {
    let packages = history.list_packages()?;
    let mut by_source: BTreeMap<String, usize> = BTreeMap::new();
    let mut updates = 0usize;
    let mut last_refresh: Option<String> = None;

    for pkg in &packages {
        *by_source.entry(pkg.source.clone()).or_insert(0) += 1;
        if pkg.has_update() {
            updates += 1;
        }
        if let Some(checked) = &pkg.last_checked {
            match &last_refresh {
                Some(current) if checked > current => last_refresh = Some(checked.clone()),
                None => last_refresh = Some(checked.clone()),
                _ => {}
            }
        }
    }

    let drift = match crate::core::db::open(&app_state.config.db_path) {
        Ok(db) => match ConfigSync::detect_drift(&app_state.config, &db) {
            Ok(report) => DriftJson {
                available: true,
                added: report.config_only.len(),
                removed: report.db_only.len(),
                changed: report.modified.len(),
                message: None,
            },
            Err(err) => DriftJson {
                available: false,
                added: 0,
                removed: 0,
                changed: 0,
                message: Some(err.to_string()),
            },
        },
        Err(err) => DriftJson {
            available: false,
            added: 0,
            removed: 0,
            changed: 0,
            message: Some(err.to_string()),
        },
    };

    if json {
        let payload = StatusJson {
            schema_version: JSON_SCHEMA_VERSION,
            installed_total: packages.len(),
            installed_by_source: by_source,
            updates_available: updates,
            last_refresh,
            repository_drift: drift,
        };
        let mut out = Output::new();
        out.set_style(OutputStyle::Json);
        out.print(serde_json::to_string_pretty(&payload).map_err(IiError::JsonError)?);
        return Ok(());
    }

    let out = Output::new();
    if out.style() == OutputStyle::Polished
        && out.verbosity() != crate::cli::output::Verbosity::Quiet
        && out.uses_ansi()
    {
        crate::cli::logo::show();
    }
    if out.style() == OutputStyle::Polished {
        out.header(format!(
            "{} tracked package{}  ·  {} update{} available",
            packages.len(),
            if packages.len() == 1 { "" } else { "s" },
            updates,
            if updates == 1 { "" } else { "s" }
        ));
        if !by_source.is_empty() {
            out.blank();
            out.subheader("By source");
            for (source, count) in by_source {
                out.key_value(source, count.to_string());
            }
        }
        out.blank();
        if !drift.available {
            out.warning(format!(
                "Repository check unavailable ({})",
                drift.message.as_deref().unwrap_or("unknown")
            ));
        } else if drift.added + drift.removed + drift.changed == 0 {
            out.success("Repositories in sync");
        } else {
            out.warning(format!(
                "Repositories: {} added, {} removed, {} changed",
                drift.added, drift.removed, drift.changed
            ));
            out.hint("Inspect", "ii repo status");
        }
        out.key_value(
            "Last check",
            last_refresh.as_deref().unwrap_or("unavailable"),
        );
        if updates > 0 {
            out.hint("Review", "ii list --updates");
        }
        return Ok(());
    }
    out.header("System Status");
    out.key_value("Installed packages", packages.len().to_string());
    if by_source.is_empty() {
        out.print("  (no installed packages recorded)");
    } else {
        out.subheader("By source");
        for (source, count) in &by_source {
            out.print(format!("  {}: {}", source, count));
        }
    }
    out.key_value("Updates available", updates.to_string());
    match &last_refresh {
        Some(ts) => out.key_value("Last refresh check", ts),
        None => out.key_value("Last refresh check", "unavailable"),
    }

    out.blank();
    out.subheader("Repository drift");
    if drift.available {
        out.print(format!(
            "  added={}, removed={}, changed={}",
            drift.added, drift.removed, drift.changed
        ));
    } else {
        out.print(format!(
            "  unavailable ({})",
            drift.message.as_deref().unwrap_or("unknown")
        ));
    }

    Ok(())
}

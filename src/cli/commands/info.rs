//! Installed package detail command handler.

use serde::Serialize;

use crate::cli::output::{Output, OutputStyle};
use crate::core::errors::{IiError, Result};
use crate::core::history::History;

const JSON_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Serialize)]
struct InfoJson {
    schema_version: u32,
    name: String,
    source: String,
    version: String,
    slot: String,
    install_path: Option<String>,
    repo_name: String,
    install_mode: String,
    install_date: String,
    latest_available: Option<String>,
    has_update: bool,
    verification: Option<serde_json::Value>,
    recent_history: Vec<HistoryEntryJson>,
}

#[derive(Debug, Serialize)]
struct HistoryEntryJson {
    id: i64,
    action: String,
    timestamp: String,
    success: bool,
    undone: bool,
}

/// Show detail for one installed package.
pub fn cmd_info(history: &History, package: &str, json: bool) -> Result<()> {
    if let Some(language) = package.strip_prefix("lang:") {
        return super::language::language_info(history, language, json);
    }
    let (name, source) = match package.split_once(':') {
        Some(("github", name)) => (name, Some("git-github")),
        Some(("gitlab", name)) => (name, Some("git-gitlab")),
        _ => (package, None),
    };
    let pkg = if let Some(source) = source {
        history
            .list_packages()?
            .into_iter()
            .find(|p| p.name == name && p.source == source)
    } else {
        history.get_package(name)?
    }
    .ok_or_else(|| IiError::PackageNotInstalled(package.to_string()))?;

    let slots: Vec<String> = history
        .list_packages()?
        .into_iter()
        .filter(|p| p.name == name && source.is_none_or(|s| p.source == s))
        .map(|p| p.slot)
        .collect();

    let recent = history.get_package_history(name)?;
    let evidence = recent
        .iter()
        .find(|op| {
            op.slot == pkg.slot
                && op.success
                && !op.undone
                && matches!(op.action.as_str(), "install" | "update")
        })
        .map(|op| history.verification(op.id))
        .transpose()?
        .flatten();
    let recent: Vec<_> = recent.into_iter().take(10).collect();

    if json {
        let payload = InfoJson {
            verification:evidence.as_ref().map(|v|serde_json::json!({"publisher":v.verified_key_fingerprint,"expected_sha256":v.expected_checksum,"computed_sha256":v.computed_checksum})),
            schema_version: JSON_SCHEMA_VERSION,
            name: pkg.name.clone(),
            source: pkg.source.clone(),
            version: pkg.version.clone(),
            slot: pkg.slot.clone(),
            install_path: pkg.install_dir.clone(),
            repo_name: pkg.repo_name.clone(),
            install_mode: pkg.install_mode.clone(),
            install_date: pkg.install_date.clone(),
            latest_available: pkg.latest_available.clone(),
            has_update: pkg.has_update(),
            recent_history: recent
                .iter()
                .map(|op| HistoryEntryJson {
                    id: op.id,
                    action: op.action.as_str().to_string(),
                    timestamp: op.timestamp.to_rfc3339(),
                    success: op.success,
                    undone: op.undone,
                })
                .collect(),
        };
        let mut out = Output::new();
        out.set_style(OutputStyle::Json);
        out.print(serde_json::to_string_pretty(&payload).map_err(IiError::JsonError)?);
        return Ok(());
    }

    let out = Output::new();
    out.header(format!("Package: {}", pkg.name));
    out.key_value("Source", &pkg.source);
    out.key_value("Version", &pkg.version);
    out.key_value("Slot", &pkg.slot);
    if let Some(v) = evidence {
        if let Some(pin) = v.verified_key_fingerprint {
            out.key_value("Verified publisher", pin);
        } else if v.expected_checksum.is_some() {
            out.key_value("Verification", "SHA-256 only");
        } else {
            out.key_value("Verification", "No expected checksum recorded");
        }
        out.key_value("Computed SHA256", v.computed_checksum);
    }
    if slots.len() > 1 {
        out.key_value("Slots", slots.join(", "));
    }
    if let Some(path) = &pkg.install_dir {
        out.key_value("Install path", path);
    }
    out.key_value("Repository", &pkg.repo_name);
    out.key_value("Install mode", &pkg.install_mode);
    out.key_value("Installed at", &pkg.install_date);
    if let Some(latest) = &pkg.latest_available {
        out.key_value("Latest available", latest);
    }
    if pkg.has_update() {
        out.info("Update available");
    }

    if !recent.is_empty() {
        out.blank();
        out.subheader("Recent history");
        for op in &recent {
            out.print(format!(
                "  #{} {} {} ({})",
                op.id,
                op.action.as_str(),
                op.timestamp.format("%Y-%m-%d %H:%M"),
                if op.undone {
                    "undone"
                } else if op.success {
                    "ok"
                } else {
                    "failed"
                }
            ));
        }
    }

    Ok(())
}

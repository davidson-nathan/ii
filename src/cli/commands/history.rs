//! History command handler

use std::collections::BTreeMap;

use crate::cli::output::Output;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History};
use crate::core::source::PackageSource;

/// Convert an action to a human-readable label for display.
fn action_display_label(action: &Action) -> &'static str {
    match action {
        Action::Install => "install",
        Action::Remove => "remove",
        Action::InstallSys => "install (native)",
        Action::InstallCross => "install (cross)",
        Action::InstallGit => "install (git)",
        Action::InstallAppImage => "install (appimage)",
        Action::InstallFlatpak => "install (flatpak)",
        Action::Update => "update",
        Action::Purge => "purge",
        Action::Unknown(_) => "unknown",
    }
}

/// Convert a package source to a short display label.
fn source_display_label(source: &PackageSource) -> &'static str {
    match source {
        PackageSource::Native => "native",
        PackageSource::CrossDeb => "deb",
        PackageSource::CrossRpm => "rpm",
        PackageSource::CrossZst => "zst",
        PackageSource::Tar => "tar",
        PackageSource::GitHub => "git",
        PackageSource::GitLab => "git",
        PackageSource::AppImage => "appimage",
        PackageSource::Flatpak => "flatpak",
        PackageSource::Url => "url",
    }
}

/// Wrap text to fit within a specified width, preserving column alignment
fn wrap_text(text: &str, width: usize) -> Vec<String> {
    if text.len() <= width {
        return vec![text.to_string()];
    }

    let mut lines = Vec::new();
    let mut current_line = String::new();
    let mut current_len = 0;

    for word in text.split_whitespace() {
        let word_len = word.len();

        if current_len == 0 {
            // First word in line
            if word_len <= width {
                current_line = word.to_string();
                current_len = word_len;
            } else {
                // Word is longer than width, break it
                for c in word.chars() {
                    if current_len >= width {
                        lines.push(current_line.clone());
                        current_line = String::new();
                        current_len = 0;
                    }
                    current_line.push(c);
                    current_len += 1;
                }
            }
        } else if current_len + 1 + word_len <= width {
            // Word fits in current line
            current_line.push(' ');
            current_line.push_str(word);
            current_len += 1 + word_len;
        } else {
            // Word doesn't fit, start new line
            lines.push(current_line.clone());
            current_line = word.to_string();
            current_len = word_len;
        }
    }

    if !current_line.is_empty() {
        lines.push(current_line);
    }

    if lines.is_empty() {
        lines.push(text[..width.min(text.len())].to_string());
    }

    lines
}

/// Show operation history
pub fn cmd_history(
    history: &History,
    limit: Option<usize>,
    package: Option<&str>,
    operation: Option<&str>,
    source: Option<&str>,
) -> Result<()> {
    let out = Output::new();
    let operation_filter = operation
        .map(|value| value.parse::<Action>())
        .transpose()
        .map_err(|e| {
            IiError::ValidationError(format!(
                "Invalid operation '{}': {}",
                operation.unwrap_or_default(),
                e
            ))
        })?;
    let source_filter = source
        .map(|value| value.parse::<PackageSource>())
        .transpose()
        .map_err(|e| {
            IiError::ValidationError(format!(
                "Invalid source '{}': {}",
                source.unwrap_or_default(),
                e
            ))
        })?;

    let operations = history.list_filtered(limit, package, operation_filter, source_filter)?;

    if operations.is_empty() {
        out.section_header("Transaction History");
        out.print("No transactions recorded.");
        return Ok(());
    }

    out.section_header("Transaction History");
    out.blank();

    // Column widths
    const ID_WIDTH: usize = 6;
    const DATE_WIDTH: usize = 20;
    const ACTION_WIDTH: usize = 17;
    const TYPE_WIDTH: usize = 8;
    const PACKAGE_WIDTH: usize = 30;
    const COMMAND_WIDTH: usize = 40;
    const TOTAL_WIDTH: usize = ID_WIDTH
        + 1
        + DATE_WIDTH
        + 1
        + ACTION_WIDTH
        + 1
        + TYPE_WIDTH
        + 1
        + PACKAGE_WIDTH
        + 1
        + COMMAND_WIDTH;

    // Display header
    out.print(format!(
        "{:<id_width$} {:<date_width$} {:<action_width$} {:<type_width$} {:<package_width$} {:<command_width$}",
        "ID",
        "Date",
        "Action",
        "Type",
        "Package",
        "Command",
        id_width = ID_WIDTH,
        date_width = DATE_WIDTH,
        action_width = ACTION_WIDTH,
        type_width = TYPE_WIDTH,
        package_width = PACKAGE_WIDTH,
        command_width = COMMAND_WIDTH
    ));
    out.separator_with('-', TOTAL_WIDTH);

    for op in &operations {
        let slot = if op.slot == "default" {
            String::new()
        } else {
            format!("@{}", op.slot)
        };
        let undone_marker = if op.undone { " [undone]" } else { "" };

        let action_label = action_display_label(&op.action);
        let source_label = source_display_label(&op.source);

        // Avoid duplicate 'v' in version display
        let version_display = if let Some(ver) = op.version.as_deref() {
            if ver.starts_with('v') {
                format!(" {}", ver)
            } else {
                format!(" v{}", ver)
            }
        } else {
            String::new()
        };

        let pkg_display = format!("{}{}{}{}", op.package, slot, version_display, undone_marker);

        let date_display = op.timestamp.format("%Y-%m-%d %H:%M:%S").to_string();

        // Get the command or construct one from the action and package
        let cmd_display = if let Some(cmd) = op.command.as_deref() {
            cmd.to_string()
        } else {
            // Construct a short command using type filter syntax (e.g., git:package)
            match &op.action {
                Action::Install => format!("ii install {}", op.package),
                Action::Remove => format!("ii remove {}", op.package),
                Action::InstallSys => format!("ii install native:{}", op.package),
                Action::InstallCross => match op.source {
                    PackageSource::Tar => format!("ii install tar:{}", op.package),
                    PackageSource::CrossDeb => format!("ii install deb:{}", op.package),
                    PackageSource::CrossRpm => format!("ii install rpm:{}", op.package),
                    PackageSource::CrossZst => format!("ii install zst:{}", op.package),
                    _ => format!("ii install {}", op.package),
                },
                Action::InstallGit => format!("ii install git:{}", op.package),
                Action::InstallAppImage => format!("ii install appimage:{}", op.package),
                Action::InstallFlatpak => format!("ii install flatpak:{}", op.package),
                Action::Update => "ii update".to_string(),
                Action::Purge => format!("ii purge {}", op.package),
                Action::Unknown(ref s) => format!("ii {}", s),
            }
        };

        // Wrap text for each column if needed
        let id_lines = wrap_text(&op.id.to_string(), ID_WIDTH);
        let date_lines = wrap_text(&date_display, DATE_WIDTH);
        let action_lines = wrap_text(action_label, ACTION_WIDTH);
        let type_lines = wrap_text(source_label, TYPE_WIDTH);
        let pkg_lines = wrap_text(&pkg_display, PACKAGE_WIDTH);
        let cmd_lines = wrap_text(&cmd_display, COMMAND_WIDTH);

        // Find the maximum number of lines
        let max_lines = id_lines
            .len()
            .max(date_lines.len())
            .max(action_lines.len())
            .max(type_lines.len())
            .max(pkg_lines.len())
            .max(cmd_lines.len());

        // Print each row with proper alignment
        for i in 0..max_lines {
            let id = id_lines.get(i).map(|s| s.as_str()).unwrap_or("");
            let date = date_lines.get(i).map(|s| s.as_str()).unwrap_or("");
            let action = action_lines.get(i).map(|s| s.as_str()).unwrap_or("");
            let type_ = type_lines.get(i).map(|s| s.as_str()).unwrap_or("");
            let pkg = pkg_lines.get(i).map(|s| s.as_str()).unwrap_or("");
            let cmd = cmd_lines.get(i).map(|s| s.as_str()).unwrap_or("");

            out.print(format!(
                "{:<id_width$} {:<date_width$} {:<action_width$} {:<type_width$} {:<package_width$} {:<command_width$}",
                id,
                date,
                action,
                type_,
                pkg,
                cmd,
                id_width = ID_WIDTH,
                date_width = DATE_WIDTH,
                action_width = ACTION_WIDTH,
                type_width = TYPE_WIDTH,
                package_width = PACKAGE_WIDTH,
                command_width = COMMAND_WIDTH
            ));
        }
    }

    // Summary
    let mut counts = BTreeMap::new();
    for op in &operations {
        *counts
            .entry(action_display_label(&op.action))
            .or_insert(0usize) += 1;
    }

    out.separator_with('-', TOTAL_WIDTH);
    out.print(format!("Transactions shown: {}", operations.len()));
    for (action, count) in counts {
        out.print(format!("  - {}: {}", action, count));
    }

    out.blank();
    out.print(":: Use 'ii undo <id>' to undo a transaction");
    out.print(":: Use 'ii redo <id>' to redo an undone transaction");

    Ok(())
}

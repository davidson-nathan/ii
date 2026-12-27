//! Shared presentation helpers for history, undo, and redo.

use crate::core::time::Timestamp;

use crate::cli::render::table::CellColor;
use crate::core::history::{Action, Operation};
use crate::core::source::PackageSource;

pub const DEFAULT_LIMIT: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryLayout {
    Wide,
    WithoutAction,
    Narrow,
}

pub const fn select_layout(width: Option<usize>) -> HistoryLayout {
    match width {
        Some(width) if width < 72 => HistoryLayout::Narrow,
        Some(width) if width < 102 => HistoryLayout::WithoutAction,
        _ => HistoryLayout::Wide,
    }
}

pub fn action_display_label(action: &Action) -> &'static str {
    match action {
        Action::Install => "install",
        Action::Remove => "remove",
        Action::InstallSys => "install · native",
        Action::InstallCross => "install · cross",
        Action::InstallGit => "install · git",
        Action::InstallAppImage => "install · appimage",
        Action::InstallFlatpak => "install · flatpak",
        Action::Update => "update",
        Action::Purge => "purge",
        Action::Unknown(_) => "unknown",
    }
}

pub fn source_display_label(source: &PackageSource) -> &'static str {
    match source {
        PackageSource::Native => "native",
        PackageSource::CrossDeb => "Debian",
        PackageSource::CrossRpm => "RPM",
        PackageSource::CrossZst => "ZST",
        PackageSource::Tar => "tarball",
        PackageSource::GitHub => "GitHub",
        PackageSource::GitLab => "GitLab",
        PackageSource::AppImage => "AppImage",
        PackageSource::Flatpak => "Flatpak",
        PackageSource::Url => "URL",
        PackageSource::Language => "Language",
    }
}

pub fn short_timestamp(timestamp: Timestamp) -> String {
    timestamp.format("%b %d, %H:%M").to_string()
}

pub fn detail_timestamp(timestamp: Timestamp) -> String {
    timestamp.format("%b %d, %Y at %H:%M:%S UTC").to_string()
}

pub fn package_display(operation: &Operation) -> String {
    let slot = if operation.slot == "default" {
        String::new()
    } else {
        format!(" @{}", operation.slot)
    };
    let version = operation
        .version
        .as_deref()
        .map(|version| {
            if version.starts_with('v') {
                format!(" {version}")
            } else {
                format!(" v{version}")
            }
        })
        .unwrap_or_default();
    format!("{}{}{}", operation.package, slot, version)
}

pub fn is_undoable(operation: &Operation) -> bool {
    operation.action.is_undoable() && operation.success && !operation.undone
}

pub fn status_token(operation: &Operation) -> (&'static str, CellColor) {
    if operation.undone {
        ("◌ undone", CellColor::Yellow)
    } else if operation.success {
        ("● ok", CellColor::Green)
    } else {
        ("● failed", CellColor::Red)
    }
}

pub fn truncate_ellipsis(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    if max_chars == 0 {
        return String::new();
    }
    if max_chars == 1 {
        return "…".to_string();
    }
    let prefix: String = text.chars().take(max_chars - 1).collect();
    format!("{prefix}…")
}

pub fn recorded_command(operation: &Operation) -> String {
    operation
        .command
        .clone()
        .unwrap_or_else(|| match operation.action {
            Action::Install => format!("ii install {}", operation.package),
            Action::Remove => format!("ii remove {}", operation.package),
            Action::InstallSys => format!("ii install native:{}", operation.package),
            Action::InstallCross => format!(
                "ii install {}:{}",
                source_prefix(&operation.source),
                operation.package
            ),
            Action::InstallGit => format!("ii install git:{}", operation.package),
            Action::InstallAppImage => format!("ii install app:{}", operation.package),
            Action::InstallFlatpak => format!("ii install fpk:{}", operation.package),
            Action::Update => format!("ii update {}", operation.package),
            Action::Purge => format!("ii purge {}", operation.package),
            Action::Unknown(ref action) => format!("ii {action}"),
        })
}

fn source_prefix(source: &PackageSource) -> &'static str {
    match source {
        PackageSource::CrossDeb => "deb",
        PackageSource::CrossRpm => "rpm",
        PackageSource::CrossZst => "zst",
        PackageSource::Tar => "tar",
        _ => "install",
    }
}

pub fn reverse_command(operation: &Operation) -> String {
    let package = if operation.slot == "default" {
        operation.package.clone()
    } else {
        format!("{}@{}", operation.package, operation.slot)
    };
    match operation.action {
        Action::Install
        | Action::InstallSys
        | Action::InstallCross
        | Action::InstallGit
        | Action::InstallAppImage
        | Action::InstallFlatpak => format!("ii remove {package}"),
        Action::Remove | Action::Purge => format!("ii install {package}"),
        _ => String::new(),
    }
}

pub fn footer_summary(operations: &[Operation]) -> String {
    let mut segments = vec![format!("{} transactions", operations.len())];
    let undoable = operations
        .iter()
        .filter(|operation| is_undoable(operation))
        .count();
    let failed = operations
        .iter()
        .filter(|operation| !operation.success)
        .count();
    if undoable > 0 {
        segments.push(format!("{undoable} undoable"));
    }
    if failed > 0 {
        segments.push(format!("{failed} failed"));
    }
    segments.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::history::Operation;

    fn operation(action: Action, success: bool, undone: bool) -> Operation {
        Operation {
            id: 42,
            action,
            package: "工具".into(),
            source: PackageSource::GitHub,
            slot: "beta".into(),
            version: Some("1.2.3".into()),
            details: None,
            timestamp: Timestamp::from_unix_seconds(1_784_401_262),
            success,
            output: None,
            undone,
            undone_at: None,
            undone_by_id: None,
            command: None,
        }
    }

    #[test]
    fn labels_status_dates_and_commands_are_stable() {
        let op = operation(Action::InstallGit, true, false);
        assert_eq!(action_display_label(&op.action), "install · git");
        assert_eq!(source_display_label(&op.source), "GitHub");
        assert_eq!(status_token(&op), ("● ok", CellColor::Green));
        assert_eq!(short_timestamp(op.timestamp), "Jul 18, 19:01");
        assert_eq!(
            detail_timestamp(op.timestamp),
            "Jul 18, 2026 at 19:01:02 UTC"
        );
        assert_eq!(package_display(&op), "工具 @beta v1.2.3");
        assert_eq!(reverse_command(&op), "ii remove 工具@beta");
    }

    #[test]
    fn truncation_layout_and_footer_are_safe() {
        assert_eq!(truncate_ellipsis("工具abc", 3), "工具…");
        assert_eq!(truncate_ellipsis("工具", 1), "…");
        assert_eq!(select_layout(Some(60)), HistoryLayout::Narrow);
        assert_eq!(select_layout(Some(80)), HistoryLayout::WithoutAction);
        assert_eq!(select_layout(None), HistoryLayout::Wide);
        let failed = operation(Action::Update, false, false);
        let op = operation(Action::Install, true, false);
        assert_eq!(
            footer_summary(&[op, failed]),
            "2 transactions · 1 undoable · 1 failed"
        );
    }
}

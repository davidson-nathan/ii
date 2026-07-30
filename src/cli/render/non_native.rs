//! Non-native install/remove display helpers.
//!
//! Shared plan → phase → result language for ii-managed sources
//! (git, url, appimage, tar, flatpak, cross). Formatters are pure
//! strings so unit tests do not need a terminal.

use crate::cli::output::{Output, Verbosity};

/// Fixed phase vocabulary for non-native operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpPhase {
    Resolving,
    Checking,
    Downloading,
    Verifying,
    Extracting,
    Converting,
    Building,
    Installing,
    Linking,
    Desktop,
    Recording,
    Cleaning,
    Done,
}

impl OpPhase {
    /// Stable label used in phase lines (`:: Downloading...`).
    pub fn label(self) -> &'static str {
        match self {
            Self::Resolving => "Resolving",
            Self::Checking => "Checking",
            Self::Downloading => "Downloading",
            Self::Verifying => "Verifying",
            Self::Extracting => "Extracting",
            Self::Converting => "Converting",
            Self::Building => "Building",
            Self::Installing => "Installing",
            Self::Linking => "Linking",
            Self::Desktop => "Desktop",
            Self::Recording => "Recording",
            Self::Cleaning => "Cleaning",
            Self::Done => "Done",
        }
    }
}

/// Preflight summary for a non-native install.
#[derive(Debug, Clone, Default)]
pub struct InstallPlan {
    /// Source kind shown in the header (`git`, `url`, `tar`, ...).
    pub source_kind: String,
    pub package: String,
    pub version: Option<String>,
    pub source: Option<String>,
    pub slot: Option<String>,
    pub target: Option<String>,
    pub asset: Option<String>,
    /// Privilege mode: `user` or `system`.
    pub mode: Option<String>,
    pub dry_run: bool,
}

impl InstallPlan {
    pub fn new(source_kind: impl Into<String>, package: impl Into<String>) -> Self {
        Self {
            source_kind: source_kind.into(),
            package: package.into(),
            ..Default::default()
        }
    }

    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    pub fn source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }

    pub fn slot(mut self, slot: impl Into<String>) -> Self {
        self.slot = Some(slot.into());
        self
    }

    pub fn target(mut self, target: impl Into<String>) -> Self {
        self.target = Some(target.into());
        self
    }

    pub fn asset(mut self, asset: impl Into<String>) -> Self {
        self.asset = Some(asset.into());
        self
    }

    pub fn mode(mut self, mode: impl Into<String>) -> Self {
        self.mode = Some(mode.into());
        self
    }

    pub fn dry_run(mut self, dry_run: bool) -> Self {
        self.dry_run = dry_run;
        self
    }
}

/// Default cap for paths listed in a remove plan (extra paths become a count).
pub const DEFAULT_REMOVE_PATH_CAP: usize = 12;

/// Preflight summary for a non-native remove.
#[derive(Debug, Clone)]
pub struct RemovePlan {
    pub source_kind: String,
    pub package: String,
    pub slot: Option<String>,
    pub source: Option<String>,
    /// Paths / artifacts that will be deleted.
    pub paths: Vec<String>,
    /// Extra notes (e.g. history will record remove).
    pub notes: Vec<String>,
    /// Max paths to list before summarizing remaining as a count.
    pub max_paths: usize,
}

impl RemovePlan {
    pub fn new(source_kind: impl Into<String>, package: impl Into<String>) -> Self {
        Self {
            source_kind: source_kind.into(),
            package: package.into(),
            slot: None,
            source: None,
            paths: Vec::new(),
            notes: Vec::new(),
            max_paths: DEFAULT_REMOVE_PATH_CAP,
        }
    }

    pub fn slot(mut self, slot: impl Into<String>) -> Self {
        self.slot = Some(slot.into());
        self
    }

    pub fn source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }

    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.paths.push(path.into());
        self
    }

    pub fn paths<I, S>(mut self, paths: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.paths.extend(paths.into_iter().map(Into::into));
        self
    }

    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    pub fn max_paths(mut self, max: usize) -> Self {
        self.max_paths = max.max(1);
        self
    }
}

/// Format an install plan block (no trailing newline).
pub fn format_install_plan(plan: &InstallPlan) -> String {
    let mut lines = Vec::new();
    let header = if plan.dry_run {
        format!("Install ({}) [dry-run]", plan.source_kind)
    } else {
        format!("Install ({})", plan.source_kind)
    };
    lines.push(header);
    lines.push(format!("  Package:   {}", plan.package));
    if let Some(ref version) = plan.version {
        lines.push(format!("  Version:   {}", version));
    }
    if let Some(ref source) = plan.source {
        lines.push(format!("  Source:    {}", source));
    }
    if let Some(ref slot) = plan.slot {
        lines.push(format!("  Slot:      {}", slot));
    }
    if let Some(ref target) = plan.target {
        lines.push(format!("  Target:    {}", target));
    }
    if let Some(ref asset) = plan.asset {
        lines.push(format!("  Asset:     {}", asset));
    }
    if let Some(ref mode) = plan.mode {
        lines.push(format!("  Mode:      {}", mode));
    }
    lines.join("\n")
}

/// Format a remove plan block (no trailing newline).
pub fn format_remove_plan(plan: &RemovePlan) -> String {
    let mut lines = Vec::new();
    lines.push(format!("Remove ({})", plan.source_kind));
    lines.push(format!("  Package:   {}", plan.package));
    if let Some(ref slot) = plan.slot {
        lines.push(format!("  Slot:      {}", slot));
    }
    if let Some(ref source) = plan.source {
        lines.push(format!("  Source:    {}", source));
    }
    if !plan.paths.is_empty() {
        lines.push("  Remove:".to_string());
        let cap = plan.max_paths;
        let shown = plan.paths.len().min(cap);
        for path in plan.paths.iter().take(shown) {
            lines.push(format!("    - {}", path));
        }
        let remaining = plan.paths.len().saturating_sub(shown);
        if remaining > 0 {
            lines.push(format!("    - ... and {} more", remaining));
        }
    }
    for note in &plan.notes {
        lines.push(format!("  Note:      {}", note));
    }
    lines.join("\n")
}

/// Format a phase line (`Downloading...` or `Linking launcher -> ...`).
pub fn format_phase(phase: OpPhase, detail: Option<&str>) -> String {
    match detail {
        Some(d) if !d.is_empty() => format!("{} {}", phase.label(), d),
        _ => format!("{}...", phase.label()),
    }
}

/// Stable final success line for installs: `Installed foo v1.2.3 (git)`.
pub fn format_install_result(package: &str, version: Option<&str>, source: Option<&str>) -> String {
    let mut s = format!("Installed {}", package);
    if let Some(v) = version.filter(|v| !v.is_empty()) {
        s.push(' ');
        s.push_str(v);
    }
    if let Some(src) = source.filter(|s| !s.is_empty()) {
        s.push_str(" (");
        s.push_str(src);
        s.push(')');
    }
    s
}

/// Stable final success line for removes: `Removed bar (appimage)`.
pub fn format_remove_result(package: &str, source: Option<&str>) -> String {
    match source.filter(|s| !s.is_empty()) {
        Some(src) => format!("Removed {} ({})", package, src),
        None => format!("Removed {}", package),
    }
}

/// Multi-package tally: `Removed 3/3` or `Installed 2, failed 1`.
pub fn format_batch_tally(op: &str, success: usize, total: usize, failed: usize) -> String {
    if failed == 0 {
        format!("{} {}/{}", op, success, total)
    } else if success == 0 {
        format!("{} 0/{}, failed {}", op, total, failed)
    } else {
        format!("{} {}, failed {}", op, success, failed)
    }
}

/// Print install plan through `Output` (suppressed when quiet).
pub fn print_install_plan(out: &Output, plan: &InstallPlan) {
    if out.verbosity() == Verbosity::Quiet {
        return;
    }
    out.print(format_install_plan(plan));
    out.blank();
}

/// Print remove plan through `Output` (suppressed when quiet).
pub fn print_remove_plan(out: &Output, plan: &RemovePlan) {
    if out.verbosity() == Verbosity::Quiet {
        return;
    }
    out.print(format_remove_plan(plan));
    out.blank();
}

/// Print a phase line using the pacman-style `::` section header.
///
/// At quiet verbosity nothing is emitted (final success lines still print).
/// Spinners are owned by callers and already no-op when not a TTY.
pub fn phase(out: &Output, phase: OpPhase, detail: Option<&str>) {
    out.section_header(&format_phase(phase, detail));
}

/// Print install success via `out.success` (always, including quiet).
pub fn print_install_result(
    out: &Output,
    package: &str,
    version: Option<&str>,
    source: Option<&str>,
) {
    out.success(format_install_result(package, version, source));
}

/// Print remove success via `out.success` (always, including quiet).
pub fn print_remove_result(out: &Output, package: &str, source: Option<&str>) {
    out.success(format_remove_result(package, source));
}

/// Print multi-package tally via `out.success` / `out.warning`.
pub fn print_batch_tally(out: &Output, op: &str, success: usize, total: usize, failed: usize) {
    let msg = format_batch_tally(op, success, total, failed);
    if failed == 0 {
        out.success(msg);
    } else if success == 0 {
        out.error(msg);
    } else {
        out.warning(msg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_plan_includes_core_fields() {
        let plan = InstallPlan::new("git", "foo")
            .version("v1.2.3")
            .source("github:owner/foo")
            .slot("default")
            .target("/home/u/.local/share/ii/apps/foo")
            .asset("foo-x86_64.tar.gz (12.4 MiB)")
            .mode("user");
        let text = format_install_plan(&plan);
        assert!(text.starts_with("Install (git)"));
        assert!(text.contains("Package:   foo"));
        assert!(text.contains("Version:   v1.2.3"));
        assert!(text.contains("Source:    github:owner/foo"));
        assert!(text.contains("Slot:      default"));
        assert!(text.contains("Target:    /home/u/.local/share/ii/apps/foo"));
        assert!(text.contains("Asset:     foo-x86_64.tar.gz (12.4 MiB)"));
        assert!(text.contains("Mode:      user"));
    }

    #[test]
    fn install_plan_marks_dry_run() {
        let plan = InstallPlan::new("tar", "go").dry_run(true);
        let text = format_install_plan(&plan);
        assert!(text.starts_with("Install (tar) [dry-run]"));
    }

    #[test]
    fn remove_plan_caps_long_path_lists() {
        let mut plan = RemovePlan::new("appimage", "bar")
            .slot("default")
            .source("appimage")
            .note("history will record remove")
            .max_paths(3);
        for i in 0..5 {
            plan = plan.path(format!("/tmp/path-{}", i));
        }
        let text = format_remove_plan(&plan);
        assert!(text.starts_with("Remove (appimage)"));
        assert!(text.contains("Package:   bar"));
        assert!(text.contains("Slot:      default"));
        assert!(text.contains("/tmp/path-0"));
        assert!(text.contains("/tmp/path-2"));
        assert!(!text.contains("/tmp/path-3"));
        assert!(text.contains("... and 2 more"));
        assert!(text.contains("history will record remove"));
    }

    #[test]
    fn phase_labels_match_vocabulary() {
        assert_eq!(format_phase(OpPhase::Downloading, None), "Downloading...");
        assert_eq!(
            format_phase(OpPhase::Linking, Some("launcher -> /bin/foo")),
            "Linking launcher -> /bin/foo"
        );
        assert_eq!(OpPhase::Resolving.label(), "Resolving");
        assert_eq!(OpPhase::Checking.label(), "Checking");
        assert_eq!(OpPhase::Extracting.label(), "Extracting");
        assert_eq!(OpPhase::Building.label(), "Building");
        assert_eq!(OpPhase::Installing.label(), "Installing");
        assert_eq!(OpPhase::Recording.label(), "Recording");
    }

    #[test]
    fn result_and_tally_lines_are_stable() {
        assert_eq!(
            format_install_result("foo", Some("v1.2.3"), Some("git")),
            "Installed foo v1.2.3 (git)"
        );
        assert_eq!(
            format_remove_result("bar", Some("appimage")),
            "Removed bar (appimage)"
        );
        assert_eq!(format_batch_tally("Removed", 3, 3, 0), "Removed 3/3");
        assert_eq!(
            format_batch_tally("Installed", 2, 3, 1),
            "Installed 2, failed 1"
        );
        assert_eq!(
            format_batch_tally("Removed", 0, 2, 2),
            "Removed 0/2, failed 2"
        );
    }
}

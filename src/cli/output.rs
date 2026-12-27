//! Unified Output API
//!
//! This module provides a centralized API for all terminal output in the project.
//! All output (print, error, warning, success, info, debug, verbose) should go through
//! this API to ensure consistent formatting and verbosity control.
//!
//! No direct println!, eprintln!, or print! macros should be used in the codebase.
//! Instead, use the Output struct and its methods.

use std::fmt;
use std::str::FromStr;

use crate::cli::theme::ThemeConfig;

// Re-export render components
pub use crate::cli::render::non_native::{
    phase as non_native_phase, print_batch_tally, print_install_operation, print_install_result,
    print_remove_operation, print_remove_result, InstallOperation, OpPhase, RemoveOperation,
};
pub use crate::cli::render::progress::{HybridProgress, PacmanProgress, ProgressConfig};
pub use crate::cli::render::table::{Cell, CellColor, Column, Row, Table};
pub use crate::cli::render::template::{DepInfo, Template, TemplateSection};
pub use crate::cli::render::transaction::{PackageInfo, TransactionDisplay, UpgradeInfo};

/// Verbosity levels for output control
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verbosity {
    Quiet,
    #[default]
    Normal,
    Verbose,
    Debug,
}

/// Output style types
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OutputStyle {
    #[default]
    Polished,
    Compact,
    Plain, // No colors or styling
    Json,  // Machine-readable JSON on stdout
}

impl OutputStyle {
    /// Return the stable configuration value for this style.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Polished => "polished",
            Self::Compact => "compact",
            Self::Plain => "plain",
            Self::Json => "json",
        }
    }
}

impl fmt::Display for OutputStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for OutputStyle {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "polished" | "default" => Ok(Self::Polished),
            "compact" => Ok(Self::Compact),
            _ => Err(format!(
                "Invalid output style '{}'. Expected 'polished' or 'compact'.",
                value
            )),
        }
    }
}

/// Main output handler for the entire application
#[derive(Debug)]
pub struct Output {
    verbosity: Verbosity,
    style: OutputStyle,
    use_colors: bool,
    theme: ThemeConfig,
}

impl Output {
    /// Create a new Output with default settings
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with specific verbosity level
    pub fn with_verbosity(verbosity: Verbosity) -> Self {
        Self {
            verbosity,
            ..Default::default()
        }
    }

    /// Create with specific style
    pub fn with_style(style: OutputStyle) -> Self {
        Self {
            style,
            ..Default::default()
        }
    }

    /// Create with colors enabled/disabled
    pub fn with_colors(use_colors: bool) -> Self {
        Self {
            use_colors,
            ..Default::default()
        }
    }

    /// Create with a specific theme.
    pub fn with_theme(theme: ThemeConfig) -> Self {
        Self {
            theme,
            ..Default::default()
        }
    }

    /// Set verbosity level
    pub fn set_verbosity(&mut self, verbosity: Verbosity) {
        self.verbosity = verbosity;
    }

    /// Get current verbosity
    pub fn verbosity(&self) -> Verbosity {
        self.verbosity
    }

    /// Set output style
    pub fn set_style(&mut self, style: OutputStyle) {
        self.style = style;
    }

    /// Get the configured output style.
    pub fn style(&self) -> OutputStyle {
        self.style
    }

    /// Enable or disable colors
    pub fn set_colors(&mut self, use_colors: bool) {
        self.use_colors = use_colors;
    }

    /// Return whether colors are enabled before style-specific ANSI suppression.
    pub fn colors_enabled(&self) -> bool {
        self.use_colors
    }

    /// Return whether this output instance will emit ANSI escape sequences.
    pub fn uses_ansi(&self) -> bool {
        self.use_ansi()
    }

    /// Set active theme.
    pub fn set_theme(&mut self, theme: ThemeConfig) {
        self.theme = theme;
    }

    /// Get active theme.
    pub fn theme(&self) -> ThemeConfig {
        self.theme
    }

    fn use_ansi(&self) -> bool {
        self.use_colors && self.style != OutputStyle::Plain && self.style != OutputStyle::Json
    }

    fn emits_stdout(&self) -> bool {
        self.verbosity != Verbosity::Quiet
    }

    fn style_label(&self, text: &str, color: &str) -> String {
        self.theme
            .style_text(text, color, self.theme.bold_labels, false, self.use_ansi())
    }

    // ============================================================
    // Output Methods
    // ============================================================

    /// Print a blank line
    pub fn blank(&self) {
        if self.emits_stdout() {
            println!();
        }
    }

    /// Print a blank line if not in quiet mode
    pub fn blank_if_normal(&self) {
        if self.verbosity >= Verbosity::Normal {
            println!();
        }
    }

    /// Print a message (always, regardless of verbosity)
    pub fn print(&self, msg: impl AsRef<str>) {
        if self.emits_stdout() {
            println!("{}", msg.as_ref());
        }
    }

    /// Print a message with newline (always)
    pub fn printn(&self, msg: impl AsRef<str>) {
        self.print(msg);
    }

    /// Print a formatted message (always)
    pub fn print_fmt(&self, fmt: fmt::Arguments<'_>) {
        if self.emits_stdout() {
            println!("{}", fmt);
        }
    }

    /// Print a message only in normal or higher verbosity
    pub fn normal(&self, msg: impl AsRef<str>) {
        if self.verbosity >= Verbosity::Normal {
            println!("{}", msg.as_ref());
        }
    }

    /// Print a formatted message in normal mode
    pub fn normal_fmt(&self, fmt: fmt::Arguments<'_>) {
        if self.verbosity >= Verbosity::Normal {
            println!("{}", fmt);
        }
    }

    /// Print a message only in verbose mode
    pub fn verbose(&self, msg: impl AsRef<str>) {
        if self.verbosity >= Verbosity::Verbose {
            println!("[VERBOSE] {}", msg.as_ref());
        }
    }

    /// Print a formatted message in verbose mode
    pub fn verbose_fmt(&self, fmt: fmt::Arguments<'_>) {
        if self.verbosity >= Verbosity::Verbose {
            println!("[VERBOSE] {}", fmt);
        }
    }

    /// Print a message only in debug mode
    pub fn debug(&self, msg: impl AsRef<str>) {
        if self.verbosity >= Verbosity::Debug {
            println!("[DEBUG] {}", msg.as_ref());
        }
    }

    /// Print a formatted message in debug mode
    pub fn debug_fmt(&self, fmt: fmt::Arguments<'_>) {
        if self.verbosity >= Verbosity::Debug {
            println!("[DEBUG] {}", fmt);
        }
    }

    // ============================================================
    // Styled Output Methods (no emojis)
    // ============================================================

    /// Print an error message (to stderr)
    pub fn error(&self, msg: impl AsRef<str>) {
        let formatted = self.format_error(msg.as_ref());
        eprintln!("{}", formatted);
    }

    /// Print backend-provided error text without adding an ii error prefix.
    ///
    /// Package managers commonly use a lowercase `error:` prefix. Keeping that
    /// text intact distinguishes backend context from ii's actionable error.
    pub fn raw_error(&self, msg: impl AsRef<str>) {
        eprintln!("{}", msg.as_ref());
    }

    /// Print ii's final actionable error with the stable capitalized prefix.
    pub fn fatal_error(&self, msg: impl AsRef<str>) {
        eprintln!("Error: {}", msg.as_ref());
    }

    /// Print a formatted error message
    pub fn error_fmt(&self, fmt: fmt::Arguments<'_>) {
        let msg = fmt.to_string();
        let formatted = self.format_error(&msg);
        eprintln!("{}", formatted);
    }

    /// Print an error with context (error + message)
    pub fn error_with(&self, context: impl AsRef<str>, msg: impl AsRef<str>) {
        let formatted = self.format_error_with(context.as_ref(), msg.as_ref());
        eprintln!("{}", formatted);
    }

    /// Print a warning message (stderr; presentation never changes transaction semantics)
    pub fn warning(&self, msg: impl AsRef<str>) {
        if self.verbosity != Verbosity::Quiet {
            let formatted = self.format_warning(msg.as_ref());
            eprintln!("{}", formatted);
        }
    }

    /// Print a formatted warning message (stderr)
    pub fn warning_fmt(&self, fmt: fmt::Arguments<'_>) {
        if self.verbosity != Verbosity::Quiet {
            let msg = fmt.to_string();
            eprintln!("{}", self.format_warning(&msg));
        }
    }

    /// Emit JSON payload exclusively on stdout.
    pub fn print_json(&self, payload: &str) {
        println!("{}", payload);
    }

    /// Print a success message
    pub fn success(&self, msg: impl AsRef<str>) {
        if self.verbosity != Verbosity::Quiet {
            println!("{}", self.format_success(msg.as_ref()));
        }
    }

    /// Print a formatted success message
    pub fn success_fmt(&self, fmt: fmt::Arguments<'_>) {
        if self.verbosity != Verbosity::Quiet {
            let msg = fmt.to_string();
            println!("{}", self.format_success(&msg));
        }
    }

    /// Print an info message
    pub fn info(&self, msg: impl AsRef<str>) {
        if self.verbosity != Verbosity::Quiet {
            println!("{}", self.format_info(msg.as_ref()));
        }
    }

    /// Print a formatted info message
    pub fn info_fmt(&self, fmt: fmt::Arguments<'_>) {
        if self.verbosity != Verbosity::Quiet {
            let msg = fmt.to_string();
            println!("{}", self.format_info(&msg));
        }
    }

    /// Print a header/title
    pub fn header(&self, title: impl AsRef<str>) {
        if self.verbosity != Verbosity::Quiet {
            println!("{}", self.format_header(title.as_ref()));
        }
    }

    /// Print a subheader
    pub fn subheader(&self, title: impl AsRef<str>) {
        if self.verbosity != Verbosity::Quiet {
            println!("{}", self.format_subheader(title.as_ref()));
        }
    }

    /// Print a list item
    pub fn list_item(&self, item: impl AsRef<str>) {
        if self.verbosity != Verbosity::Quiet {
            println!(" - {}", item.as_ref());
        }
    }

    /// Print a list item with bullet
    pub fn bullet(&self, item: impl AsRef<str>) {
        if self.verbosity != Verbosity::Quiet {
            println!(" * {}", item.as_ref());
        }
    }

    /// Print a key-value pair
    pub fn key_value(&self, key: impl AsRef<str>, value: impl AsRef<str>) {
        if self.verbosity != Verbosity::Quiet {
            if self.style == OutputStyle::Polished {
                let key = format!("{:<18}", key.as_ref());
                println!("{}  {}", self.muted(&key), value.as_ref());
            } else {
                println!("{}: {}", key.as_ref(), value.as_ref());
            }
        }
    }

    // ============================================================
    // Formatting Helpers (no emojis)
    // ============================================================

    pub fn muted(&self, text: &str) -> String {
        self.theme
            .style_text(text, self.theme.dimmed, false, false, self.use_ansi())
    }

    pub fn hint(&self, label: &str, command: &str) {
        if self.style == OutputStyle::Polished {
            self.print(format!(
                "{}  {}",
                self.muted(&format!("{label:<14}")),
                self.style_label(command, self.theme.primary)
            ));
        } else {
            self.print(format!("{label}: {command}"));
        }
    }

    /// Format an error message
    pub fn format_error(&self, msg: &str) -> String {
        if self.style == OutputStyle::Polished && self.use_ansi() {
            return format!("{} {msg}", self.style_label("× Error:", self.theme.error));
        }
        if !self.use_ansi() {
            if self.style == OutputStyle::Compact {
                format!("error: {}", msg)
            } else {
                format!("Error: {}", msg)
            }
        } else if self.style == OutputStyle::Compact {
            format!("{} {}", self.style_label("error:", self.theme.error), msg)
        } else {
            format!("{} {}", self.style_label("Error:", self.theme.error), msg)
        }
    }

    /// Format an error with context
    pub fn format_error_with(&self, context: &str, msg: &str) -> String {
        if !self.use_ansi() {
            if self.style == OutputStyle::Compact {
                format!("error: {}: {}", context, msg)
            } else {
                format!("Error: {}: {}", context, msg)
            }
        } else if self.style == OutputStyle::Compact {
            format!(
                "{} {}: {}",
                self.style_label("error:", self.theme.error),
                context,
                msg
            )
        } else {
            format!(
                "{} {}: {}",
                self.style_label("Error:", self.theme.error),
                context,
                msg
            )
        }
    }

    /// Format a warning message
    pub fn format_warning(&self, msg: &str) -> String {
        if self.style == OutputStyle::Polished {
            return format!("{} {msg}", self.style_label("!", self.theme.warning));
        }
        if !self.use_ansi() {
            format!("warning: {}", msg)
        } else {
            format!(
                "{} {}",
                self.style_label("warning:", self.theme.warning),
                msg
            )
        }
    }

    /// Format a success message
    pub fn format_success(&self, msg: &str) -> String {
        if self.style == OutputStyle::Polished {
            return format!("{} {msg}", self.style_label("✓", self.theme.success));
        }
        if !self.use_ansi() {
            format!("success: {}", msg)
        } else {
            format!(
                "{} {}",
                self.style_label("success:", self.theme.success),
                msg
            )
        }
    }

    /// Format an info message
    pub fn format_info(&self, msg: &str) -> String {
        if self.style == OutputStyle::Polished {
            return format!("{} {msg}", self.style_label("›", self.theme.info));
        }
        if !self.use_ansi() {
            format!("info: {}", msg)
        } else {
            format!("{} {}", self.style_label("info:", self.theme.info), msg)
        }
    }

    /// Format a header/title
    pub fn format_header(&self, title: &str) -> String {
        if self.style == OutputStyle::Compact {
            return title.to_string();
        }
        if self.style == OutputStyle::Polished {
            return self.style_label(title, self.theme.primary);
        }
        if !self.use_ansi() {
            format!("{}\n{}", title, "=".repeat(title.len()))
        } else {
            let styled = self.theme.style_text(
                title,
                self.theme.primary,
                self.theme.bold_headers,
                false,
                true,
            );
            format!("{}\n{}", styled, "=".repeat(title.len()))
        }
    }

    /// Format a subheader
    pub fn format_subheader(&self, title: &str) -> String {
        if self.style == OutputStyle::Polished {
            return self.muted(title);
        }
        if !self.use_ansi() {
            title.to_string()
        } else {
            self.theme.style_text(
                title,
                self.theme.secondary,
                self.theme.bold_headers,
                false,
                true,
            )
        }
    }

    /// Format a separator line
    pub fn separator(&self) {
        if self.emits_stdout() && self.style != OutputStyle::Polished {
            println!("{}", "-".repeat(60));
        }
    }

    /// Format a separator line with custom character
    pub fn separator_with(&self, char: char, len: usize) {
        if self.verbosity != Verbosity::Quiet && self.style != OutputStyle::Polished {
            println!("{}", char.to_string().repeat(len));
        }
    }

    // ============================================================
    // Pacman-Style Output Methods
    // ============================================================

    /// Print a section header with :: prefix (pacman-style)
    pub fn section_header(&self, text: &str) {
        if self.verbosity == Verbosity::Quiet {
            return;
        }
        if self.style == OutputStyle::Polished {
            self.header(text);
        } else if !self.use_ansi() {
            println!(":: {}", text);
        } else {
            let prefix = self.theme.style_text(
                "::",
                self.theme.primary,
                self.theme.bold_headers,
                false,
                true,
            );
            println!("{} {}", prefix, text);
        }
    }

    /// Print a transaction summary
    pub fn transaction(&self, display: &TransactionDisplay) {
        let rendered = display.render_with_style(self.style, &self.theme, self.use_ansi());
        if !rendered.is_empty() {
            self.print(rendered.trim_end());
        }
    }

    /// Print a table
    pub fn table(&self, table: &Table) {
        let rendered = if self.style == OutputStyle::Polished {
            table.polished(
                &self.theme,
                self.use_ansi(),
                crate::infra::terminal::stdout_width(),
            )
        } else {
            table.render_with_theme_and_colors(&self.theme, self.use_ansi())
        };
        if !rendered.is_empty() {
            self.print(rendered.trim_end());
        }
    }

    /// Print a template
    pub fn template(&self, template: &Template) {
        self.print(template.render());
    }

    /// Print package information
    pub fn package_info(
        &self,
        name: &str,
        version: &str,
        description: Option<&str>,
        repository: Option<&str>,
        size: Option<&str>,
    ) {
        if self.verbosity == Verbosity::Quiet {
            return;
        }
        let formatted_name = self.theme.style_text(
            name,
            self.theme.package,
            self.theme.bold_highlight,
            false,
            self.use_ansi(),
        );
        self.section_header(&format!("Package: {}", formatted_name));
        let formatted_version =
            self.theme
                .style_text(version, self.theme.version, false, false, self.use_ansi());
        println!("   Version: {}", formatted_version);
        if let Some(repo) = repository {
            println!("   Repository: {}", repo);
        }
        if let Some(desc) = description {
            println!("   Description: {}", desc);
        }
        if let Some(s) = size {
            println!("   Size: {}", s);
        }
    }

    /// Print a progress bar line (pacman-style)
    pub fn progress_line(
        &self,
        name: &str,
        downloaded: u64,
        total: u64,
        speed: Option<&str>,
        eta: Option<&str>,
    ) {
        if self.verbosity == Verbosity::Quiet {
            return;
        }
        if !crate::infra::terminal::progress_enabled() {
            return;
        }
        let percent = if total > 0 {
            ((downloaded.min(total) as f64 / total as f64) * 100.0) as u8
        } else {
            0
        };

        // Fixed-width name column (25 chars)
        let name_display: String = name.chars().take(25).collect();

        // Size
        let size = format_size(downloaded);

        // Progress bar (40 chars)
        let bar_len = crate::infra::terminal::stdout_width()
            .unwrap_or(100)
            .saturating_sub(65)
            .clamp(4, 40);
        let filled = if total > 0 {
            (bar_len as f64 * (percent as f64 / 100.0)) as usize
        } else {
            0
        };
        let filled = filled.min(bar_len);
        let empty = bar_len - filled;
        let bar = if self.style == OutputStyle::Polished {
            format!("{}{}", "━".repeat(filled), "·".repeat(empty))
        } else {
            format!("[{}{}]", "#".repeat(filled), "-".repeat(empty))
        };

        // Build the line
        let mut line = format!("{:<25} {:>10}", name_display, size);

        if let Some(s) = speed {
            line.push_str(&format!(" {:>12}", s));
        }

        if let Some(e) = eta {
            line.push_str(&format!(" {:>5}", e));
        }

        line.push_str(&format!(" {} {:>3}%", bar, percent));

        if !self.use_ansi() {
            println!("{}", line);
        } else {
            println!(
                "{}",
                self.theme
                    .style_text(&line, self.theme.progress, false, false, true)
            );
        }
    }
}

/// Format bytes as human-readable size
fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GiB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MiB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KiB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

impl Default for Output {
    fn default() -> Self {
        let theme = if let Ok(active_theme) = GLOBAL_THEME.lock() {
            *active_theme
        } else {
            ThemeConfig::default_theme()
        };
        Self {
            verbosity: current_verbosity(),
            style: current_style(),
            use_colors: COLORS.lock().ok().and_then(|v| *v).unwrap_or_else(|| {
                crate::infra::terminal::stdout_is_terminal() && ThemeConfig::should_use_colors()
            }),
            theme,
        }
    }
}

/// Global output instance
use std::sync::Mutex;
static COLORS: Mutex<Option<bool>> = Mutex::new(None);

fn init_global_theme() -> Mutex<ThemeConfig> {
    Mutex::new(ThemeConfig::default_theme())
}
fn init_global_style() -> Mutex<OutputStyle> {
    Mutex::new(OutputStyle::Polished)
}
fn init_global_verbosity() -> Mutex<Verbosity> {
    Mutex::new(Verbosity::Normal)
}
fn init_global_output() -> Mutex<Output> {
    Mutex::new(Output::new())
}

static GLOBAL_THEME: crate::infra::sync::Lazy<Mutex<ThemeConfig>> =
    crate::infra::sync::Lazy::new(init_global_theme);
static GLOBAL_STYLE: crate::infra::sync::Lazy<Mutex<OutputStyle>> =
    crate::infra::sync::Lazy::new(init_global_style);
static GLOBAL_VERBOSITY: crate::infra::sync::Lazy<Mutex<Verbosity>> =
    crate::infra::sync::Lazy::new(init_global_verbosity);
static GLOBAL_OUTPUT: crate::infra::sync::Lazy<Mutex<Output>> =
    crate::infra::sync::Lazy::new(init_global_output);

/// Get the globally selected style used by newly created Output instances.
pub fn current_style() -> OutputStyle {
    GLOBAL_STYLE
        .lock()
        .map(|style| *style)
        .unwrap_or(OutputStyle::Polished)
}

/// Get the globally selected verbosity used by newly created Output instances.
pub fn current_verbosity() -> Verbosity {
    GLOBAL_VERBOSITY
        .lock()
        .map(|value| *value)
        .unwrap_or(Verbosity::Normal)
}

/// Set the globally selected style for existing and future Output instances.
pub fn set_style(style: OutputStyle) {
    if let Ok(mut active_style) = GLOBAL_STYLE.lock() {
        *active_style = style;
    }
    if let Ok(mut out) = GLOBAL_OUTPUT.lock() {
        out.set_style(style);
    }
}

/// Get a reference to the global Output instance
pub fn output() -> std::sync::MutexGuard<'static, Output> {
    GLOBAL_OUTPUT.lock().expect("failed to lock output")
}

/// Initialize global output with verbosity
pub fn init(verbosity: Verbosity) {
    if let Ok(mut active_verbosity) = GLOBAL_VERBOSITY.lock() {
        *active_verbosity = verbosity;
    }
    if let Ok(mut out) = GLOBAL_OUTPUT.lock() {
        out.set_verbosity(verbosity);
    }
}

/// Initialize global output with custom settings
pub fn configure(verbosity: Verbosity, use_colors: bool, style: OutputStyle) {
    if let Ok(mut colors) = COLORS.lock() {
        *colors = Some(use_colors);
    }
    if let Ok(mut active_verbosity) = GLOBAL_VERBOSITY.lock() {
        *active_verbosity = verbosity;
    }
    if let Ok(mut active_style) = GLOBAL_STYLE.lock() {
        *active_style = style;
    }
    if let Ok(mut out) = GLOBAL_OUTPUT.lock() {
        out.set_verbosity(verbosity);
        out.set_colors(use_colors);
        out.set_style(style);
    }
}

/// Set the globally active theme for all newly created Output instances.
pub fn set_theme(theme: ThemeConfig) {
    if let Ok(mut active_theme) = GLOBAL_THEME.lock() {
        *active_theme = theme;
    }
    if let Ok(mut out) = GLOBAL_OUTPUT.lock() {
        out.set_theme(theme);
    }
}

/// Get the currently configured global theme.
pub fn current_theme() -> ThemeConfig {
    if let Ok(active_theme) = GLOBAL_THEME.lock() {
        *active_theme
    } else {
        ThemeConfig::default_theme()
    }
}

/// Initialize global output with custom settings and theme.
pub fn configure_with_theme(
    verbosity: Verbosity,
    use_colors: bool,
    style: OutputStyle,
    theme: ThemeConfig,
) {
    if let Ok(mut active_verbosity) = GLOBAL_VERBOSITY.lock() {
        *active_verbosity = verbosity;
    }
    set_theme(theme);
    configure(verbosity, use_colors, style);
}

// ============================================================
// Convenience functions that use global output
// ============================================================

/// Print to stdout (use Output::print instead)
pub fn print(msg: impl AsRef<str>) {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.print(msg);
    }
}

/// Print to stdout with newline (use Output::printn instead)
pub fn printn(msg: impl AsRef<str>) {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.printn(msg);
    }
}

/// Print a blank line
pub fn blank() {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.blank();
    }
}

/// Print an error to stderr
pub fn error(msg: impl AsRef<str>) {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.error(msg);
    }
}

/// Print a warning
pub fn warning(msg: impl AsRef<str>) {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.warning(msg);
    }
}

/// Print a success message
pub fn success(msg: impl AsRef<str>) {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.success(msg);
    }
}

/// Print an info message
pub fn info(msg: impl AsRef<str>) {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.info(msg);
    }
}

/// Print a verbose message
pub fn verbose(msg: impl AsRef<str>) {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.verbose(msg);
    }
}

/// Print a debug message
pub fn debug(msg: impl AsRef<str>) {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.debug(msg);
    }
}

/// Print a header
pub fn header(title: impl AsRef<str>) {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.header(title);
    }
}

/// Print a list item
pub fn list_item(item: impl AsRef<str>) {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.list_item(item);
    }
}

/// Print a key-value pair
pub fn key_value(key: impl AsRef<str>, value: impl AsRef<str>) {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.key_value(key, value);
    }
}

/// Print a separator
pub fn separator() {
    if let Ok(out) = GLOBAL_OUTPUT.lock() {
        out.separator();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    fn init_output_style_lock() -> Mutex<()> {
        Mutex::new(())
    }

    static OUTPUT_STYLE_LOCK: crate::infra::sync::Lazy<Mutex<()>> =
        crate::infra::sync::Lazy::new(init_output_style_lock);

    #[test]
    fn output_style_parses_config_values() {
        assert_eq!("polished".parse(), Ok(OutputStyle::Polished));
        assert_eq!("default".parse(), Ok(OutputStyle::Polished));
        assert_eq!("compact".parse(), Ok(OutputStyle::Compact));
        let error = "minimal".parse::<OutputStyle>().unwrap_err();
        assert!(error.contains("Expected 'polished' or 'compact'"));
    }

    #[test]
    fn new_output_uses_globally_selected_style() {
        let _guard = OUTPUT_STYLE_LOCK.lock().unwrap();
        set_style(OutputStyle::Compact);

        let mut output = Output::new();
        output.set_colors(false);
        assert_eq!(output.style(), OutputStyle::Compact);
        assert_eq!(output.format_error("failed"), "error: failed");

        set_style(OutputStyle::Polished);
    }

    #[test]
    fn quiet_output_suppresses_stdout_rendering() {
        let mut out = Output::with_verbosity(Verbosity::Quiet);
        out.set_colors(false);
        assert!(!out.emits_stdout());
        assert_eq!(out.format_error("still visible"), "Error: still visible");
    }

    #[test]
    fn test_format_error() {
        let out = Output::with_style(OutputStyle::Polished);
        let formatted = out.format_error("something failed");
        assert!(formatted.contains("Error:"));
        assert!(formatted.contains("something failed"));
    }

    #[test]
    fn test_format_warning() {
        let out = Output::with_style(OutputStyle::Polished);
        let formatted = out.format_warning("be careful");
        assert!(formatted.contains("!"));
        assert!(formatted.contains("be careful"));
    }

    #[test]
    fn test_format_success() {
        let out = Output::with_style(OutputStyle::Polished);
        let formatted = out.format_success("it worked");
        assert!(formatted.contains("✓"));
        assert!(formatted.contains("it worked"));
    }

    #[test]
    fn test_format_info() {
        let out = Output::with_style(OutputStyle::Polished);
        let formatted = out.format_info("some info");
        assert!(formatted.contains("›"));
        assert!(formatted.contains("some info"));
    }

    #[test]
    fn output_overhead_under_50ms_for_100_packages() {
        let mut out = Output::with_style(OutputStyle::Polished);
        out.set_style(OutputStyle::Plain);
        out.set_colors(false);

        let start = Instant::now();
        for index in 0..100 {
            let pkg = format!("pkg-{}", index);
            let line = out.format_info(&format!("Installing {}", pkg));
            assert!(line.contains("Installing"));
        }

        assert!(start.elapsed() < Duration::from_millis(50));
    }

    #[test]
    fn test_format_header() {
        let out = Output::with_style(OutputStyle::Polished);
        let formatted = out.format_header("Test Title");
        assert!(formatted.contains("Test Title"));
        assert!(!formatted.contains('='));
    }

    #[test]
    fn test_no_colors() {
        let out = Output::with_colors(false);
        let formatted = out.format_error("test");
        assert!(!formatted.contains("\x1b["));
    }

    #[test]
    fn plain_style_disables_ansi_even_when_colors_are_enabled() {
        let mut out = Output::with_style(OutputStyle::Plain);
        out.set_colors(true);

        assert!(out.colors_enabled());
        assert!(!out.uses_ansi());
        assert!(!out.format_error("test").contains("\x1b["));
    }

    #[test]
    fn test_monochrome_theme_keeps_style_without_color_code() {
        let mut out = Output::with_theme(ThemeConfig::monochrome_theme());
        out.set_style(OutputStyle::Polished);
        out.set_colors(true);

        let formatted = out.format_error("test");
        assert!(formatted.contains("Error:"));
        assert!(!formatted.contains("[31m"));
        assert!(!formatted.contains("[32m"));
    }
}

//! Shared construction and styling for interactive progress displays.

use std::borrow::Cow;
use std::io::IsTerminal;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};

/// Visibility policy for a progress display.
#[derive(Debug, Clone, Copy)]
pub enum Visibility {
    /// Use the terminal behavior provided by indicatif.
    Default,
    /// Require enabled progress and an interactive stderr.
    InteractiveStderr,
    /// Require enabled progress and an interactive stdout.
    InteractiveStdout,
}

/// Configurable progress bar or spinner. A missing length creates a spinner.
#[derive(Debug, Clone)]
pub struct BarConfig {
    pub length: Option<u64>,
    pub template: Option<Cow<'static, str>>,
    pub characters: Option<Cow<'static, str>>,
    pub tick_interval: Option<Duration>,
    pub visibility: Visibility,
}

impl Default for BarConfig {
    fn default() -> Self {
        Self {
            length: None,
            template: None,
            characters: None,
            tick_interval: None,
            visibility: Visibility::Default,
        }
    }
}

impl BarConfig {
    /// Byte transfer display used for language runtimes.
    pub fn language_bytes(total: Option<u64>) -> Self {
        let length = total.filter(|&n| n > 0);
        Self {
            length,
            template: Some(
                if length.is_some() {
                    "{msg} [{bar:32}] {percent}% {bytes}/{total_bytes} {bytes_per_sec}"
                } else {
                    "{spinner} {msg} {bytes} {bytes_per_sec}"
                }
                .into(),
            ),
            tick_interval: Some(Duration::from_millis(120)),
            visibility: Visibility::InteractiveStderr,
            ..Self::default()
        }
    }

    /// Archive extraction display for tar packages.
    pub fn tar_extraction(total: u64) -> Self {
        Self {
            length: Some(total.max(1)),
            template: Some("{spinner:.green} [{bar:40}] {percent}% {msg}".into()),
            characters: Some("█▓▒░".into()),
            ..Self::default()
        }
    }

    /// Download display with a known length.
    pub fn download(total: u64) -> Self {
        Self {
            length: Some(total),
            template: Some(
                "{prefix:.cyan} [{bar:24}] {bytes}/{total_bytes} @ {bytes_per_sec}".into(),
            ),
            characters: Some("▓░".into()),
            ..Self::default()
        }
    }

    /// Download display with speed and ETA, using the selected output style.
    pub fn download_with_eta(total: u64, polished: bool) -> Self {
        let template = if polished {
            "{prefix} {msg}\n{wide_bar} {percent:>3}%  {bytes_per_sec}  ETA {eta}"
        } else {
            "{prefix} {msg}\n{bar:40} {bytes}/{total_bytes} @ {bytes_per_sec}, ETA {eta}"
        };
        Self::determinate(total)
            .with_template(template)
            .with_characters("█▉▊▋▌▍▎▏·")
    }

    /// Create a determinate bar with the default terminal behavior.
    pub fn determinate(length: u64) -> Self {
        Self {
            length: Some(length),
            ..Self::default()
        }
    }

    /// Set or remove the total, selecting a bar or spinner.
    pub fn with_length(mut self, length: Option<u64>) -> Self {
        self.length = length;
        self
    }

    /// Override the indicatif template.
    pub fn with_template(mut self, template: impl Into<Cow<'static, str>>) -> Self {
        self.template = Some(template.into());
        self
    }

    /// Override the characters used to draw a bar.
    pub fn with_characters(mut self, characters: impl Into<Cow<'static, str>>) -> Self {
        self.characters = Some(characters.into());
        self
    }

    pub fn with_visibility(mut self, visibility: Visibility) -> Self {
        self.visibility = visibility;
        self
    }

    pub fn with_tick_interval(mut self, interval: Duration) -> Self {
        self.tick_interval = Some(interval);
        self
    }

    /// Start a shared task that clears itself when its last handle is dropped.
    pub fn start(self, message: impl Into<String>) -> ProgressTask {
        let bar = self.build();
        bar.set_message(message.into());
        ProgressTask(Arc::new(TaskInner {
            bar,
            status: Mutex::new(TaskStatus::Running),
        }))
    }

    pub fn build(self) -> ProgressBar {
        let bar = match self.length {
            Some(length) => ProgressBar::new(length),
            None => ProgressBar::new_spinner(),
        };
        if self.template.is_some() || self.characters.is_some() {
            let mut style = if self.length.is_some() {
                ProgressStyle::default_bar()
            } else {
                ProgressStyle::default_spinner()
            };
            if let Some(template) = self.template {
                style = style.template(&template).expect("valid progress template");
            }
            if let Some(chars) = self.characters {
                style = style.progress_chars(&chars);
            }
            bar.set_style(style);
        }
        let visible = match self.visibility {
            Visibility::Default => {
                crate::infra::terminal::progress_enabled() && std::io::stderr().is_terminal()
            }
            Visibility::InteractiveStderr => {
                crate::infra::terminal::progress_enabled()
                    && std::io::stderr().is_terminal()
                    && crate::cli::output::current_verbosity()
                        != crate::cli::output::Verbosity::Quiet
            }
            Visibility::InteractiveStdout => {
                crate::infra::terminal::progress_enabled() && std::io::stdout().is_terminal()
            }
        };
        if !visible {
            bar.set_draw_target(ProgressDrawTarget::hidden());
        }
        if let Some(interval) = self.tick_interval {
            bar.enable_steady_tick(interval);
        }
        bar
    }
}

/// Lifecycle of a shared progress task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Running,
    Finished,
    Abandoned,
}

/// A snapshot of progress, suitable for diagnostics or other UI consumers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskSnapshot {
    pub position: u64,
    pub length: Option<u64>,
    pub status: TaskStatus,
}

struct TaskInner {
    bar: ProgressBar,
    status: Mutex<TaskStatus>,
}

impl Drop for TaskInner {
    fn drop(&mut self) {
        if *self.status.get_mut().expect("progress task lock poisoned") == TaskStatus::Running {
            self.bar.finish_and_clear();
        }
    }
}

/// A cloneable progress handle. Updates after completion are ignored.
#[derive(Clone)]
pub struct ProgressTask(Arc<TaskInner>);

impl ProgressTask {
    fn update(&self, action: impl FnOnce(&ProgressBar)) {
        let status = self.0.status.lock().expect("progress task lock poisoned");
        if *status == TaskStatus::Running {
            action(&self.0.bar);
        }
    }

    pub fn inc(&self, amount: u64) {
        self.update(|bar| bar.inc(amount));
    }

    /// Advance a task whose total is an estimate, expanding it as needed.
    pub fn inc_with_estimate(&self, amount: u64) {
        self.update(|bar| {
            let next = bar.position().saturating_add(amount);
            if let Some(length) = bar.length() {
                if next > length {
                    bar.set_length(next);
                }
            }
            bar.inc(amount);
        });
    }

    pub fn set_position(&self, position: u64) {
        self.update(|bar| bar.set_position(position));
    }

    pub fn set_length(&self, length: u64) {
        self.update(|bar| bar.set_length(length));
    }

    pub fn set_message(&self, message: impl Into<String>) {
        self.update(|bar| bar.set_message(message.into()));
    }

    pub fn set_prefix(&self, prefix: impl Into<String>) {
        self.update(|bar| bar.set_prefix(prefix.into()));
    }

    pub fn snapshot(&self) -> TaskSnapshot {
        let status = self.0.status.lock().expect("progress task lock poisoned");
        TaskSnapshot {
            position: self.0.bar.position(),
            length: self.0.bar.length(),
            status: *status,
        }
    }

    /// Complete and clear the display.
    pub fn clear(&self) {
        self.complete(TaskStatus::Finished, None);
    }

    /// Complete with a visible final message.
    pub fn finish(&self, message: impl Into<String>) {
        self.complete(TaskStatus::Finished, Some(message.into()));
    }

    /// Stop with a visible failure message.
    pub fn abandon(&self, message: impl Into<String>) {
        self.complete(TaskStatus::Abandoned, Some(message.into()));
    }

    fn complete(&self, outcome: TaskStatus, message: Option<String>) {
        let mut status = self.0.status.lock().expect("progress task lock poisoned");
        if *status != TaskStatus::Running {
            return;
        }
        *status = outcome;
        match (outcome, message) {
            (TaskStatus::Abandoned, Some(message)) => self.0.bar.abandon_with_message(message),
            (_, Some(message)) => self.0.bar.finish_with_message(message),
            (_, None) => self.0.bar.finish_and_clear(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_lengths_select_determinate_or_indeterminate_display() {
        assert_eq!(BarConfig::language_bytes(Some(42)).length, Some(42));
        assert_eq!(BarConfig::language_bytes(Some(0)).length, None);
        assert_eq!(BarConfig::language_bytes(None).length, None);
    }

    #[test]
    fn download_display_fits_on_one_line_without_a_completion_message() {
        let config = BarConfig::download(862);
        let template = config.template.unwrap();
        assert!(!template.contains('\n'));
        assert!(!template.contains("{msg}"));
        assert!(template.contains("{bytes}/{total_bytes}"));
        assert_eq!(config.length, Some(862));
    }

    #[test]
    fn shared_tasks_stop_accepting_updates_after_completion() {
        let task = BarConfig::determinate(10)
            .with_visibility(Visibility::InteractiveStderr)
            .start("test");
        let other = task.clone();
        task.inc_with_estimate(12);
        assert_eq!(other.snapshot().length, Some(12));
        other.clear();
        task.inc(10);
        task.set_message("ignored");
        assert_eq!(
            task.snapshot(),
            TaskSnapshot {
                position: 12,
                length: Some(12),
                status: TaskStatus::Finished,
            }
        );
    }

    #[test]
    fn task_can_abandon_without_marking_success() {
        let task = BarConfig::default()
            .with_visibility(Visibility::InteractiveStderr)
            .start("test");
        task.inc(3);
        task.abandon("failed");
        task.clear();
        assert_eq!(task.snapshot().status, TaskStatus::Abandoned);
        assert_eq!(task.snapshot().position, 3);
    }

    #[test]
    fn custom_bar_tracks_progress() {
        let bar = BarConfig {
            length: Some(10),
            visibility: Visibility::InteractiveStderr,
            ..BarConfig::default()
        }
        .build();
        bar.inc(4);
        assert_eq!(bar.position(), 4);
        assert_eq!(bar.length(), Some(10));
        bar.finish_and_clear();
    }
}

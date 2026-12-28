//! Multi-progress bar manager for concurrent downloads
//!
//! Manages multiple concurrent progress bars with proper terminal layout
//! and coordination.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use indicatif::{MultiProgress, ProgressBar};

use super::download_bar::DownloadProgressBar;
use super::{apply_spinner_style, SpinnerOptions};
use crate::infra::cursor::Cursor;

/// Multi-progress bar manager for concurrent operations
pub struct MultiProgressManager {
    multi: Arc<MultiProgress>,
    bars: Arc<Mutex<HashMap<String, ProgressBar>>>,
    use_colors: bool,
}

impl MultiProgressManager {
    /// Create a new multi-progress bar manager
    pub fn new() -> Self {
        let multi = MultiProgress::new();
        if !crate::infra::terminal::progress_enabled()
            || !crate::infra::terminal::stdout_is_terminal()
        {
            multi.set_draw_target(indicatif::ProgressDrawTarget::hidden());
        }
        Self {
            multi: Arc::new(multi),
            bars: Arc::new(Mutex::new(HashMap::new())),
            use_colors: true,
        }
    }

    /// Create with color support
    pub fn with_colors(use_colors: bool) -> Self {
        let mut manager = Self::new();
        manager.use_colors = use_colors;
        manager
    }

    /// Add a download progress bar
    ///
    /// # Arguments
    /// * `id` - Unique identifier for this download
    /// * `name` - Display name for the download
    /// * `total_bytes` - Total size in bytes
    pub fn add_download_bar(&self, id: &str, name: &str, total_bytes: u64) -> DownloadProgressBar {
        let out = crate::cli::output::Output::new();
        let bar = self.multi.add(
            super::BarConfig::download_with_eta(
                total_bytes,
                out.style() == crate::cli::output::OutputStyle::Polished,
            )
            .build(),
        );
        self.bars
            .lock()
            .unwrap()
            .insert(id.to_string(), bar.clone());
        DownloadProgressBar::from_bar(bar, name, total_bytes, self.use_colors)
    }

    /// Add an operation progress bar (for non-download operations)
    ///
    /// # Arguments
    /// * `id` - Unique identifier for this operation
    /// * `message` - Initial message to display
    pub fn add_operation_bar(&self, id: &str, message: &str) -> ProgressBar {
        // Hide cursor for spinner animation
        Cursor::hide();

        let bar = self.multi.add(super::BarConfig::default().build());
        apply_spinner_style(&bar, SpinnerOptions::default());
        bar.set_message(message.to_string());

        // Store reference
        let mut bars = self.bars.lock().unwrap();
        bars.insert(id.to_string(), bar.clone());

        bar
    }

    /// Add a generic progress bar
    ///
    /// # Arguments
    /// * `id` - Unique identifier for this progress bar
    /// * `total` - Total value for the progress bar
    /// * `message` - Initial message to display
    pub fn add_bar(&self, id: &str, total: u64, message: &str) -> ProgressBar {
        let bar = self.multi.add(
            super::BarConfig {
                length: Some(total),
                ..super::BarConfig::default()
            }
            .build(),
        );

        bar.set_style(
            indicatif::ProgressStyle::default_bar()
                .template("{msg}")
                .unwrap(),
        );
        bar.set_message(format!("[TEST] {}", message));

        // Store reference
        let mut bars = self.bars.lock().unwrap();
        bars.insert(id.to_string(), bar.clone());

        bar
    }

    /// Remove a progress bar by ID
    pub fn remove_bar(&self, id: &str) {
        let mut bars = self.bars.lock().unwrap();
        if let Some(bar) = bars.remove(id) {
            self.multi.remove(&bar);
        }
    }

    /// Get a progress bar by ID
    pub fn get_bar(&self, id: &str) -> Option<ProgressBar> {
        let bars = self.bars.lock().unwrap();
        bars.get(id).cloned()
    }

    /// Update a progress bar message
    pub fn update_message(&self, id: &str, message: &str) {
        if let Some(bar) = self.get_bar(id) {
            bar.set_message(message.to_string());
        }
    }

    /// Increment a progress bar
    pub fn inc(&self, id: &str, delta: u64) {
        if let Some(bar) = self.get_bar(id) {
            bar.inc(delta);
        }
    }

    /// Set a progress bar position
    pub fn set_position(&self, id: &str, pos: u64) {
        if let Some(bar) = self.get_bar(id) {
            bar.set_position(pos);
        }
    }

    /// Finish a progress bar with a message
    pub fn finish_with_message(&self, id: &str, message: &str) {
        if let Some(bar) = self.get_bar(id) {
            bar.finish_with_message(format!("[TEST] {}", message));
        }
        self.remove_bar(id);
        // Show cursor after spinner finishes
        Cursor::show();
    }

    /// Finish a progress bar silently (no message printed)
    pub fn finish(&self, id: &str) {
        if let Some(bar) = self.get_bar(id) {
            bar.finish();
        }
        self.remove_bar(id);
        // Show cursor after spinner finishes
        Cursor::show();
    }

    /// Abandon a progress bar with a message (for errors)
    pub fn abandon_with_message(&self, id: &str, message: &str) {
        if let Some(bar) = self.get_bar(id) {
            bar.abandon_with_message(message.to_string());
        }
        self.remove_bar(id);
        // Show cursor after spinner finishes
        Cursor::show();
    }

    /// Finish all progress bars
    pub fn finish_all(&self) {
        let bars = self.bars.lock().unwrap();
        for bar in bars.values() {
            if !bar.is_finished() {
                bar.finish();
            }
        }
        // Show cursor after all spinners finish
        Cursor::show();
    }

    /// Clear all progress bars
    pub fn clear(&self) {
        let mut bars = self.bars.lock().unwrap();
        for (_id, bar) in bars.drain() {
            self.multi.remove(&bar);
        }
    }

    /// Get the number of active bars
    pub fn len(&self) -> usize {
        self.bars.lock().unwrap().len()
    }

    /// Check if there are any active bars
    pub fn is_empty(&self) -> bool {
        self.bars.lock().unwrap().is_empty()
    }

    /// Enable or disable colors
    pub fn set_colors(&mut self, use_colors: bool) {
        self.use_colors = use_colors;
    }
}

impl Default for MultiProgressManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for MultiProgressManager {
    fn clone(&self) -> Self {
        Self {
            multi: Arc::clone(&self.multi),
            bars: Arc::clone(&self.bars),
            use_colors: self.use_colors,
        }
    }
}

/// Helper to create a styled progress bar message
pub fn format_progress_message(name: &str, current: u64, total: u64, use_colors: bool) -> String {
    let progress = if total > 0 {
        (current as f64 / total as f64 * 100.0) as u8
    } else {
        0
    };

    let bar_width = 40;
    let filled = (progress as f64 / 100.0 * bar_width as f64) as usize;
    let filled = filled.min(bar_width);
    let bar = "█".repeat(filled) + &" ".repeat(bar_width - filled);

    if use_colors {
        format!(
            "{}{}{} ({}/{}) [{}{}{}] {}{}{}%",
            crate::infra::ansi::Color::Reset.escape_code(),
            name,
            crate::infra::ansi::Color::Reset.escape_code(),
            current,
            total,
            crate::infra::ansi::Color::Cyan.escape_code(),
            bar,
            crate::infra::ansi::Color::Blue.escape_code(),
            crate::infra::ansi::Color::Green.escape_code(),
            crate::infra::ansi::BOLD,
            progress,
        )
    } else {
        format!("{} ({}/{}) [{}] {}%", name, current, total, bar, progress)
    }
}

/// Helper to create a spinner message
pub fn format_spinner_message(message: &str, use_colors: bool) -> String {
    if use_colors {
        format!(
            "{}{}{}{}{}",
            crate::infra::ansi::Color::Cyan.escape_code(),
            crate::infra::ansi::BOLD,
            message,
            crate::infra::ansi::RESET,
            crate::infra::ansi::Color::Reset.escape_code()
        )
    } else {
        message.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_multi_progress_manager() {
        let manager = MultiProgressManager::new();

        assert!(manager.is_empty());
        assert_eq!(manager.len(), 0);

        let _bar = manager.add_bar("test1", 100, "Test 1");
        assert_eq!(manager.len(), 1);
        assert!(!manager.is_empty());

        manager.set_position("test1", 50);
        manager.finish("test1");
        assert!(manager.is_empty());
    }

    #[test]
    fn test_finish_with_message_outputs_to_stdout() {
        let manager = MultiProgressManager::new();

        let _bar = manager.add_bar("test1", 100, "Test 1");
        manager.set_position("test1", 50);

        // finish_with_message prints to stdout - this test verifies the method exists
        // and the bar is properly cleaned up after finishing with a message
        manager.finish_with_message("test1", "Done");
        assert!(manager.is_empty());
    }

    #[test]
    fn test_finish_silent_no_output() {
        let manager = MultiProgressManager::new();

        let _bar = manager.add_bar("test1", 100, "Test 1");
        manager.set_position("test1", 50);

        // finish() does not print anything to stdout
        manager.finish("test1");
        assert!(manager.is_empty());
    }

    #[test]
    fn test_format_progress_message() {
        let msg = format_progress_message("test", 50, 100, false);
        assert!(msg.contains("test"));
        assert!(msg.contains("(50/100)"));
        assert!(msg.contains("50%"));
    }
}

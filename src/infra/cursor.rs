//! Terminal Cursor Management
//!
//! Provides utilities for controlling cursor visibility and position
//! to ensure clean UI during prompts, spinners, and loading states.

use std::io::{self, Write};

/// ANSI escape sequences for cursor control
pub struct Cursor;

impl Cursor {
    /// Hide the cursor (useful during spinners/animations)
    ///
    /// ANSI escape: `\x1b[?25l`
    pub fn hide() {
        let _ = Self::hide_to_io();
    }

    /// Show the cursor (useful during prompts/input)
    ///
    /// ANSI escape: `\x1b[?25h`
    pub fn show() {
        let _ = Self::show_to_io();
    }

    /// Move cursor to beginning of line and clear
    ///
    /// ANSI escape: `\r\x1b[K`
    pub fn clear_line() {
        let _ = Self::clear_line_to_io();
    }

    /// Hide cursor and return Result for error handling
    pub fn hide_to_io() -> io::Result<()> {
        print!("\x1b[?25l");
        io::stdout().flush()
    }

    /// Show cursor and return Result for error handling
    pub fn show_to_io() -> io::Result<()> {
        print!("\x1b[?25h");
        io::stdout().flush()
    }

    /// Clear line and return Result for error handling
    pub fn clear_line_to_io() -> io::Result<()> {
        print!("\x1b[2K\r");
        io::stdout().flush()
    }

    /// Save cursor position
    ///
    /// ANSI escape: `\x1b[s`
    pub fn save_position() {
        print!("\x1b[s");
        let _ = io::stdout().flush();
    }

    /// Restore cursor position
    ///
    /// ANSI escape: `\x1b[u`
    pub fn restore_position() {
        print!("\x1b[u");
        let _ = io::stdout().flush();
    }
}

/// RAII guard for managing cursor visibility
///
/// Automatically hides cursor on creation and restores it on drop.
/// Useful for ensuring cursor is always restored even during panics.
pub struct CursorGuard {
    was_visible: bool,
}

impl CursorGuard {
    /// Create a new guard that hides the cursor
    pub fn hide() -> Self {
        let was_visible = Self::is_cursor_visible();
        Cursor::hide();
        Self { was_visible }
    }

    /// Check if cursor is currently visible (heuristic)
    fn is_cursor_visible() -> bool {
        // Assume visible by default (can't actually query terminal state)
        true
    }
}

impl Drop for CursorGuard {
    fn drop(&mut self) {
        if self.was_visible {
            Cursor::show();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cursor_hide_show() {
        // These tests just verify the functions don't panic
        Cursor::hide();
        Cursor::show();
        Cursor::clear_line();
    }

    #[test]
    fn test_cursor_operations_return_result() {
        // Verify Result-based operations compile
        let _ = Cursor::hide_to_io();
        let _ = Cursor::show_to_io();
        let _ = Cursor::clear_line_to_io();
    }

    #[test]
    fn test_cursor_save_restore() {
        // Verify position save/restore don't panic
        Cursor::save_position();
        Cursor::restore_position();
    }

    #[test]
    fn test_cursor_guard() {
        // Test that guard can be created and dropped
        {
            let _guard = CursorGuard::hide();
            // Cursor is hidden here
        } // Cursor restored on drop
    }
}

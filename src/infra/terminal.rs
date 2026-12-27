//! Minimal terminal capability checks for terminal-owned UI.

use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};

static PROGRESS: AtomicBool = AtomicBool::new(true);

pub fn set_progress_enabled(enabled: bool) {
    PROGRESS.store(enabled, Ordering::Relaxed);
}

pub fn progress_enabled() -> bool {
    PROGRESS.load(Ordering::Relaxed)
}

/// Returns whether stdout can safely receive interactive terminal controls.
/// This uses the Rust 1.70 standard library and deliberately has no env-based
/// overrides so scripted output is deterministic.
pub fn stdout_is_terminal() -> bool {
    std::io::stdout().is_terminal()
}

/// Return the current stdout width when it is an interactive terminal.
///
/// Non-interactive output deliberately has no width: callers should select
/// their deterministic wide layout instead of inheriting an arbitrary pipe.
pub fn stdout_width() -> Option<usize> {
    if !stdout_is_terminal() {
        return None;
    }
    crate::infra::unix::terminal_size()
        .ok()
        .map(|(width, _)| width as usize)
}

/// Pure decision helper for UI components and deterministic tests.
pub const fn should_animate(is_terminal: bool) -> bool {
    is_terminal
}

#[cfg(test)]
mod tests {
    use super::should_animate;

    #[test]
    fn animation_requires_a_terminal() {
        assert!(should_animate(true));
        assert!(!should_animate(false));
    }
}

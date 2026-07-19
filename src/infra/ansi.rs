//! Fixed ANSI escape helpers for terminal formatting.

/// Reset all attributes.
pub const RESET: &str = "\x1b[0m";
/// Bold intensity.
pub const BOLD: &str = "\x1b[1m";

/// Foreground colors used by progress and loading UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Red,
    LightRed,
    Yellow,
    Green,
    LightGreen,
    Blue,
    Magenta,
    Cyan,
    LightCyan,
    White,
    Reset,
}

impl Color {
    pub fn escape_code(self) -> &'static str {
        match self {
            Color::Red => "\x1b[31m",
            Color::LightRed => "\x1b[91m",
            Color::Yellow => "\x1b[33m",
            Color::Green => "\x1b[32m",
            Color::LightGreen => "\x1b[92m",
            Color::Blue => "\x1b[34m",
            Color::Magenta => "\x1b[35m",
            Color::Cyan => "\x1b[36m",
            Color::LightCyan => "\x1b[96m",
            Color::White => "\x1b[37m",
            Color::Reset => "\x1b[39m",
        }
    }
}

/// Wrap `message` in a fixed color start sequence and reset.
///
/// Untrusted text is never interpolated into the escape sequences themselves.
pub fn paint(message: impl AsRef<str>, color: Color) -> String {
    format!("{}{}{}", color.escape_code(), message.as_ref(), RESET)
}

/// Wrap `message` in bold and a color, then reset.
pub fn paint_bold(message: impl AsRef<str>, color: Color) -> String {
    format!(
        "{}{}{}{}",
        BOLD,
        color.escape_code(),
        message.as_ref(),
        RESET
    )
}

/// Cursor left by `n` columns (`CSI n D`).
pub fn cursor_left(n: u16) -> String {
    format!("\x1b[{}D", n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_wraps_with_fixed_escapes() {
        assert_eq!(paint("hi", Color::Cyan), "\x1b[36mhi\x1b[0m");
        assert_eq!(paint_bold("x", Color::Green), "\x1b[1m\x1b[32mx\x1b[0m");
    }

    #[test]
    fn cursor_left_sequence() {
        assert_eq!(cursor_left(1000), "\x1b[1000D");
    }
}

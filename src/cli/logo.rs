//! Optional terminal branding for the root help and system status.

use std::io::{self, IsTerminal, Write};

use termage::{Config, Context, Placement, Protocol};

const MARK: &[u8] = include_bytes!("ii-mark.png");

/// Draw the embedded mark when stdout can display interactive color output.
/// Rendering failures are deliberately non-fatal to the command.
pub fn show() {
    if !io::stdout().is_terminal()
        || std::env::var_os("NO_COLOR").is_some()
        || std::env::var_os("CI").is_some()
        || std::env::var_os("TERM").is_none_or(|term| term == "dumb")
        || crate::infra::terminal::stdout_width().is_some_and(|width| width < 24)
    {
        return;
    }

    let Ok(mut context) = Context::new(Config::new().write_fd(1)) else {
        return;
    };
    if context.detect(1).is_err() || context.protocol().unwrap_or(Protocol::None) == Protocol::None
    {
        let Ok(fallback) = Context::new(
            Config::new()
                .write_fd(1)
                .protocol_override(Protocol::Halfblock),
        ) else {
            return;
        };
        context = fallback;
    }
    let Ok(image) = context.load_png(MARK) else {
        return;
    };
    let placement = Placement::builder()
        .cols(16)
        .rows(8)
        .preserve_aspect(true)
        .build();
    let _ = io::stdout().flush();
    if context.draw(&image, Some(&placement)).is_ok() && context.flush().is_ok() {
        // The upstream context removes Kitty images on drop. Leave the image
        // visible until the terminal scrolls it away when this CLI exits.
        if context.protocol().ok() == Some(Protocol::KittyGraphics) {
            std::mem::forget(context);
        }
        println!();
    }
}

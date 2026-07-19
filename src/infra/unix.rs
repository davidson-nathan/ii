//! Thin Linux UID and terminal-size helpers.

use std::io;

/// Real user ID of the calling process.
pub fn real_uid() -> u32 {
    unsafe { libc::getuid() }
}

/// Effective user ID of the calling process.
pub fn effective_uid() -> u32 {
    unsafe { libc::geteuid() }
}

/// Query terminal size via `TIOCGWINSZ` on stdout.
///
/// Returns `(columns, rows)` on success.
pub fn terminal_size() -> io::Result<(u16, u16)> {
    // libc::winsize / TIOCGWINSZ are Linux-oriented; matches previous termion usage.
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) };
    if rc == -1 {
        return Err(io::Error::last_os_error());
    }
    if size.ws_col == 0 || size.ws_row == 0 {
        return Err(io::Error::new(
            io::ErrorKind::Other,
            "terminal reported zero size",
        ));
    }
    Ok((size.ws_col, size.ws_row))
}

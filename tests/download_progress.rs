#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::fd::FromRawFd;
use std::process::{Command, Stdio};
use std::time::Duration;

use sha2::{Digest, Sha256};

// Run in a separate process so terminal detection and global progress settings are isolated.
#[tokio::test]
#[ignore]
async fn download_progress_child() {
    let Some(url) = std::env::var_os("II_TEST_DOWNLOAD_URL") else {
        return;
    };
    if std::env::var_os("II_TEST_NO_PROGRESS").is_some() {
        ii::infra::terminal::set_progress_enabled(false);
    }
    let url = url.to_string_lossy();
    let destination = std::env::var("II_TEST_DOWNLOAD_PATH").unwrap();
    let checksum = format!("{:x}", Sha256::digest(vec![b'x'; 32768]));
    ii::infra::download::Downloader::new()
        .download_and_verify_with_progress(&url, destination.as_ref(), &checksum)
        .await
        .unwrap();
}

fn run_download(terminal: bool, disable_progress: bool, known_length: bool) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/archive", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        {
            let mut reader = BufReader::new(&mut stream);
            loop {
                let mut line = String::new();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
            }
        }
        if known_length {
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 32768\r\nConnection: close\r\n\r\n")
                .unwrap();
        } else {
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")
                .unwrap();
        }
        for _ in 0..8 {
            stream.write_all(&[b'x'; 4096]).unwrap();
            std::thread::sleep(Duration::from_millis(150));
        }
    });
    let temp = tempfile::tempdir().unwrap();
    let destination = temp.path().join("archive");
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "download_progress_child",
            "--ignored",
            "--nocapture",
        ])
        .env("II_ALLOW_HTTP", "1")
        .env("II_TEST_DOWNLOAD_URL", url)
        .env("II_TEST_DOWNLOAD_PATH", &destination)
        .env("TERM", "xterm-256color")
        .env_remove("NO_COLOR")
        .stdout(Stdio::null());
    if disable_progress {
        command.env("II_TEST_NO_PROGRESS", "1");
    } else {
        command.env_remove("II_TEST_NO_PROGRESS");
    }
    let (status, output) = if terminal {
        let (mut master, slave) = unsafe {
            let mut master = -1;
            let mut slave = -1;
            let size = libc::winsize {
                ws_row: 24,
                ws_col: 100,
                ws_xpixel: 0,
                ws_ypixel: 0,
            };
            assert_eq!(
                libc::openpty(
                    &mut master,
                    &mut slave,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    &size
                ),
                0
            );
            (File::from_raw_fd(master), File::from_raw_fd(slave))
        };
        command.stderr(Stdio::from(slave));
        let mut child = command.spawn().unwrap();
        drop(command);
        let mut bytes = Vec::new();
        // Linux PTY masters return EIO when the final slave closes.
        if let Err(error) = master.read_to_end(&mut bytes) {
            assert_eq!(error.raw_os_error(), Some(libc::EIO));
        }
        (child.wait().unwrap(), bytes)
    } else {
        let output = command.stderr(Stdio::piped()).output().unwrap();
        (output.status, output.stderr)
    };
    server.join().unwrap();
    assert!(
        status.success(),
        "child failed: {}",
        String::from_utf8_lossy(&output)
    );
    assert_eq!(std::fs::read(destination).unwrap(), vec![b'x'; 32768]);
    String::from_utf8_lossy(&output).into_owned()
}

#[test]
fn verified_download_visibly_advances_in_a_terminal() {
    let output = run_download(true, false, true);
    assert!(output.contains("Downloading"), "{output:?}");
    let positions: std::collections::HashSet<_> = output
        .split(" KiB/32.00 KiB")
        .filter_map(|part| {
            part.split_whitespace()
                .last()?
                .strip_suffix(".00")?
                .parse::<u32>()
                .ok()
        })
        .filter(|position| *position > 0 && *position < 32)
        .collect();
    assert!(positions.len() >= 2, "{output:?}");
}

#[test]
fn downloads_without_a_length_show_advancing_byte_counts() {
    let output = run_download(true, false, false);
    assert!(output.contains("Downloading"), "{output:?}");
    let positions: std::collections::HashSet<_> = output
        .split("Downloading archive ")
        .filter_map(|part| {
            part.split(" KiB @")
                .next()?
                .strip_suffix(".00")?
                .parse::<u32>()
                .ok()
        })
        .filter(|position| *position > 0 && *position < 32)
        .collect();
    assert!(positions.len() >= 2, "{output:?}");
}

#[test]
fn downloads_do_not_animate_when_disabled_or_piped() {
    assert!(run_download(true, true, true).is_empty());
    assert!(run_download(false, false, true).is_empty());
}

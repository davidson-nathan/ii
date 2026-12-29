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
    if std::env::var_os("II_TEST_GIT_DOWNLOAD").is_none() {
        ii::infra::download::Downloader::new()
            .download_and_verify_with_progress(&url, destination.as_ref(), &checksum)
            .await
            .unwrap();
        return;
    }
    let mut asset = ii::app::git::GitAsset::from_name_and_url("archive".into(), url.into(), 32768);
    asset.digest = Some(format!("sha256:{checksum}"));
    let release = ii::app::git::GitRelease {
        version: "v1".into(),
        name: None,
        prerelease: false,
        assets: vec![asset.clone()],
    };
    ii::infra::verification::git_download(
        &ii::Config::default(),
        &release,
        &asset,
        "https://example.org/project/",
        destination.as_ref(),
        &mut ii::infra::download::Downloader::new(),
    )
    .await
    .unwrap();
}

fn run_download(terminal: bool, disable_progress: bool, known_length: bool) -> String {
    run_download_with_header_check(terminal, disable_progress, known_length, false)
}

fn run_download_with_header_check(
    terminal: bool,
    disable_progress: bool,
    known_length: bool,
    check_pending_headers: bool,
) -> String {
    let (release_headers, wait_for_display) = std::sync::mpsc::channel();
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
        if check_pending_headers {
            wait_for_display
                .recv_timeout(Duration::from_secs(10))
                .unwrap();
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
    if check_pending_headers {
        command.env("II_TEST_GIT_DOWNLOAD", "1");
    } else {
        command.env_remove("II_TEST_GIT_DOWNLOAD");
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
        let mut displayed_before_headers = true;
        if check_pending_headers {
            use std::os::fd::AsRawFd;
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            displayed_before_headers = false;
            while std::time::Instant::now() < deadline {
                let mut poll_fd = libc::pollfd {
                    fd: master.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                };
                if unsafe { libc::poll(&mut poll_fd, 1, 100) } <= 0 {
                    continue;
                }
                let mut buffer = [0; 4096];
                let count = master.read(&mut buffer).unwrap();
                bytes.extend_from_slice(&buffer[..count]);
                displayed_before_headers = String::from_utf8_lossy(&bytes).contains("Downloading");
                if displayed_before_headers {
                    break;
                }
            }
            release_headers.send(()).unwrap();
        }
        // Linux PTY masters return EIO when the final slave closes.
        if let Err(error) = master.read_to_end(&mut bytes) {
            assert_eq!(error.raw_os_error(), Some(libc::EIO));
        }
        assert!(
            displayed_before_headers,
            "no download activity while awaiting headers"
        );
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
fn git_download_shows_activity_before_response_headers() {
    let output = run_download_with_header_check(true, false, true, true);
    assert!(output.contains("Downloading"), "{output:?}");
}

#[test]
fn git_download_uses_release_size_when_content_length_is_missing() {
    let output = run_download_with_header_check(true, false, false, true);
    assert!(output.contains(" KiB/32.00 KiB"), "{output:?}");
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

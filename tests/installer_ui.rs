//! Check the guided installer presentation without executing the installer.

#[test]
fn guided_setup_contains_stages_and_completion() {
    let script = include_str!("../install.sh");
    for stage in [
        r#"print_stage 1 "System detection""#,
        r#"print_stage 2 "Download and verify release""#,
        r#"print_stage 2 "Build from source""#,
        r#"print_stage 3 "Install ii""#,
        r#"print_stage 4 "Complete""#,
    ] {
        assert!(script.contains(stage), "Missing stage: {stage}");
    }
    assert!(!script.contains("[####################]"));
    assert!(script.contains("Run: ii --help"));
}

#[test]
fn download_progress_is_limited_to_interactive_non_quiet_downloads() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let script = include_str!("../install.sh");
    let network = script
        .split_once("CURL_OPTIONS=")
        .unwrap()
        .1
        .split_once("# Resolve the latest release")
        .unwrap()
        .0;
    let temp = tempfile::tempdir().unwrap();
    let curl = temp.path().join("curl");
    fs::write(
        &curl,
        r#"#!/bin/bash
while (($#)); do
    case "$1" in
        --dump-header) printf 'HTTP/1.1 200 OK\r\nContent-Length: 8\r\n' > "$2"; shift 2 ;;
        -o) dest=$2; shift 2 ;;
        *) shift ;;
    esac
done
printf 1234 > "$dest"
sleep 0.4
printf 5678 >> "$dest"
"#,
    )
    .unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
    let harness = format!(
        "set -eu\nCURL_OPTIONS={network}\nQUIET=$1\nVERBOSE=false\nDOWNLOAD_PID=''\nDOWNLOAD_LINE_ACTIVE=false\nCOLOR_BLUE='' COLOR_CYAN='' COLOR_RESET=''\ncurl_download -o \"$TMP_BASE/file\" example\n"
    );
    let path = format!(
        "{}:{}",
        temp.path().display(),
        std::env::var("PATH").unwrap()
    );
    for quiet in ["true", "false"] {
        let output = Command::new("bash")
            .args(["-c", &harness, "bash", quiet])
            .env("TMP_BASE", temp.path())
            .env("PATH", &path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stdout.is_empty());
        assert!(output.stderr.is_empty());
    }
    let pty = r#"import os, pty, subprocess, sys
m, s = pty.openpty()
p = subprocess.Popen(['bash', '-c', sys.argv[1], 'bash', 'false'], stderr=s, stdout=s)
os.close(s)
chunks = []
while True:
    try:
        chunk = os.read(m, 8192)
        if not chunk: break
        chunks.append(chunk)
    except OSError: break
os.close(m)
sys.stdout.buffer.write(b''.join(chunks))
sys.exit(p.wait())
"#;
    let output = Command::new("python3")
        .args(["-c", pty, &harness])
        .env("TERM", "xterm")
        .env("TMP_BASE", temp.path())
        .env("PATH", &path)
        .output()
        .unwrap();
    assert!(output.status.success());
    let progress = String::from_utf8(output.stdout).unwrap();
    assert!(progress.contains("\x1b[2K"));
    assert!(progress.contains("━") || progress.contains("─"));
    assert!(progress.contains('%'));

    let metadata = Command::new("python3")
        .args(["-c", pty, &harness])
        .env("TERM", "xterm")
        .env("TMP_BASE", temp.path())
        .env("PATH", &path)
        .env("DOWNLOAD_METADATA", "true")
        .output()
        .unwrap();
    assert!(metadata.status.success());
    assert!(metadata.stdout.is_empty());
}

#[test]
fn cancellation_stops_download_and_removes_only_empty_created_directories() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let script = include_str!("../install.sh");
    let directories = script
        .split_once("create_tracked_directory() {")
        .unwrap()
        .1
        .split_once("# CLEANUP & SIGNAL HANDLING")
        .unwrap()
        .0;
    let cleanup = script
        .split_once("handle_interrupt() {")
        .unwrap()
        .1
        .split_once("# Set up signal handlers")
        .unwrap()
        .0;
    let network = script
        .split_once("CURL_OPTIONS=")
        .unwrap()
        .1
        .split_once("# Resolve the latest release")
        .unwrap()
        .0;
    let workspace = tempfile::tempdir().unwrap();
    let temporary = tempfile::Builder::new()
        .prefix("ii-install.")
        .tempdir_in("/tmp")
        .unwrap();
    let curl = workspace.path().join("curl");
    fs::write(
        &curl,
        r#"#!/bin/bash
trap 'printf stopped > "$STOP_MARKER"; exit 143' TERM
printf started > "$START_MARKER"
while :; do sleep 0.05; done
"#,
    )
    .unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();
    let harness = format!(
        "set -eu\nDOWNLOAD_PID='' DOWNLOAD_LINE_ACTIVE=false WORK_PID='' WORK_GROUP=false\nROLLBACK_READY=false USER_CANCELLED=false CREATED_II_GROUP=false CREATED_II_GID=''\nCREATED_DIRS=() CREATED_SYSTEM_DIRS=() EXIT_USER_CANCELLED=130\nprint_warning() {{ :; }}\ncreate_tracked_directory() {{ {directories}\nhandle_interrupt() {{ {cleanup}\nCURL_OPTIONS={network}\nQUIET=true VERBOSE=false\ntrap 'handle_interrupt 143' TERM\ntrap cleanup_on_exit EXIT\ncreate_tracked_directory \"$CREATED\" false\ncreate_tracked_directory \"$KEPT\" false\nprintf data > \"$KEPT/data\"\ncurl_download -o \"$TMP_BASE/file\" example\n"
    );
    let start = workspace.path().join("started");
    let stop = workspace.path().join("stopped");
    let created = workspace.path().join("created");
    let kept = workspace.path().join("kept");
    let mut child = Command::new("bash")
        .args(["-c", &harness])
        .env("TMP_BASE", temporary.path())
        .env("CREATED", &created)
        .env("KEPT", &kept)
        .env("START_MARKER", &start)
        .env("STOP_MARKER", &stop)
        .env(
            "PATH",
            format!(
                "{}:{}",
                workspace.path().display(),
                std::env::var("PATH").unwrap()
            ),
        )
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !start.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    if !start.exists() {
        let _ = child.kill();
        let _ = child.wait();
        panic!("fake download did not start");
    }
    unsafe {
        libc::kill(child.id() as i32, libc::SIGTERM);
    }
    assert_eq!(child.wait().unwrap().code(), Some(143));
    assert!(stop.exists(), "download was not terminated");
    assert!(!temporary.path().exists());
    assert!(!created.exists());
    assert_eq!(fs::read(kept.join("data")).unwrap(), b"data");
}

#[test]
fn user_path_setup_is_idempotent_and_quotes_directories() {
    use std::fs;
    use std::process::Command;

    let script = include_str!("../install.sh");
    let setup = script
        .split_once("if ! python3 - \"$install_path\" \"$shell_name\" <<'PY'\n")
        .unwrap()
        .1
        .split_once("\nPY\n")
        .unwrap()
        .0;
    for shell in ["bash", "zsh", "fish"] {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join("my tools' bin");
        fs::create_dir(&bin).unwrap();
        let run = || {
            Command::new("python3")
                .args(["-c", setup, bin.to_str().unwrap(), shell])
                .env("HOME", home.path())
                .env_remove("ZDOTDIR")
                .env_remove("XDG_CONFIG_HOME")
                .output()
                .unwrap()
        };
        assert!(run().status.success());
        let file = home.path().join(match shell {
            "bash" => ".bashrc",
            "zsh" => ".zshrc",
            _ => ".config/fish/conf.d/ii-path.fish",
        });
        let first = fs::read_to_string(&file).unwrap();
        assert!(run().status.success());
        assert_eq!(fs::read_to_string(&file).unwrap(), first);
        if shell == "bash" {
            let output = Command::new("bash")
                .args(["-c", "source \"$HOME/.bashrc\"; printf '%s' \"$PATH\""])
                .env("HOME", home.path())
                .output()
                .unwrap();
            assert!(output.status.success());
            assert!(String::from_utf8(output.stdout)
                .unwrap()
                .starts_with(bin.to_str().unwrap()));
        }
    }
}

#[test]
fn installer_skips_path_setup_when_directory_is_already_on_path() {
    use std::fs;
    use std::process::Command;

    // User-local setup intentionally does not modify root's shell files.
    if Command::new("id").arg("-u").output().unwrap().stdout == b"0\n" {
        return;
    }
    let script = include_str!("../install.sh");
    let function = script
        .split_once("configure_user_path() {")
        .unwrap()
        .1
        .split_once("# ==============================================================================\n# INSTALLATION FUNCTIONS")
        .unwrap()
        .0;
    let home = tempfile::tempdir().unwrap();
    let bin = home.path().join(".local/bin");
    fs::create_dir_all(&bin).unwrap();
    let harness = format!(
        "set -eu\nprint_warning() {{ exit 1; }}\nPATH_REFRESH_NEEDED=false\nconfigure_user_path() {{ {function}\nconfigure_user_path\nprintf '%s' \"$PATH_REFRESH_NEEDED\""
    );
    let run = |path: &str| {
        Command::new("bash")
            .args(["-c", &harness])
            .env("HOME", home.path())
            .env("SHELL", "/bin/bash")
            .env("INSTALL_DIR", &bin)
            .env("PATH", path)
            .output()
            .unwrap()
    };
    let base = std::env::var("PATH").unwrap();
    let present = run(&format!("{}:{base}", bin.display()));
    assert!(present.status.success());
    assert_eq!(present.stdout, b"false");
    assert!(!home.path().join(".bashrc").exists());
    let missing = run(&base);
    assert!(missing.status.success());
    assert_eq!(missing.stdout, b"true");
    assert!(home.path().join(".bashrc").exists());
}

#[test]
fn invalid_option_does_not_remove_existing_binary() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    let binary = dir.path().join("ii");
    fs::write(&binary, "existing binary").unwrap();
    let sudo = dir.path().join("sudo");
    fs::write(&sudo, "#!/bin/bash\nexit 1\n").unwrap();
    fs::set_permissions(sudo, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(
        "{}:{}",
        dir.path().display(),
        std::env::var("PATH").unwrap()
    );
    let output = Command::new("bash")
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh"))
        .arg("--unknown-option")
        .env("PATH", path)
        .env("INSTALL_DIR", dir.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read_to_string(binary).unwrap(), "existing binary");
}

#[test]
fn release_installer_pins_the_matching_tag_and_archive() {
    use std::fs;
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::copy(root.join("install.sh"), dir.path().join("install.sh")).unwrap();
    fs::write(dir.path().join("ii-v1.2.3-x86_64-linux.tar.gz"), b"archive").unwrap();
    let status = Command::new("python3")
        .arg(root.join("scripts/pin-installer.py"))
        .arg(dir.path())
        .env("GITHUB_REF_NAME", "v1.2.3")
        .status()
        .unwrap();
    assert!(status.success());
    let installer = dir.path().join("install.sh");
    let contents = fs::read_to_string(&installer).unwrap();
    assert!(contents.contains(r#"readonly INSTALLER_RELEASE_TAG="v1.2.3""#));
    assert!(contents.contains("ii-v1.2.3-x86_64-linux.tar.gz)"));
    assert!(Command::new("bash")
        .arg("-n")
        .arg(installer)
        .status()
        .unwrap()
        .success());
}

#[test]
fn release_pinning_rejects_mismatched_archives() {
    use std::fs;
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::copy(root.join("install.sh"), dir.path().join("install.sh")).unwrap();
    fs::write(dir.path().join("ii-v9.9.9-x86_64-linux.tar.gz"), b"archive").unwrap();
    let status = Command::new("python3")
        .arg(root.join("scripts/pin-installer.py"))
        .arg(dir.path())
        .env("GITHUB_REF_NAME", "v1.2.3")
        .output()
        .unwrap()
        .status;
    assert!(!status.success());
}

#[test]
fn interrupted_install_restores_binary_and_receipt() {
    use std::fs;
    use std::process::Command;

    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    let temporary = tempfile::Builder::new()
        .prefix("ii-install.")
        .tempdir_in("/tmp")
        .unwrap();
    fs::create_dir(&bin).unwrap();
    fs::write(bin.join("ii"), "new").unwrap();
    fs::write(bin.join(".ii-install.json"), "new receipt").unwrap();
    fs::write(temporary.path().join("old"), "old").unwrap();
    fs::write(temporary.path().join("receipt"), "old receipt").unwrap();

    let script = include_str!("../install.sh");
    let rollback = script
        .split_once("rollback_install() {")
        .unwrap()
        .1
        .split_once(
            "# ==============================================================================",
        )
        .unwrap()
        .0;
    let cleanup = script
        .split_once("cleanup_on_exit() {")
        .unwrap()
        .1
        .split_once("# Set up signal handlers")
        .unwrap()
        .0;
    let harness = format!(
        "set -eu\nDOWNLOAD_PID='' DOWNLOAD_LINE_ACTIVE=false USER_CANCELLED=false\ncleanup_created_directories() {{ :; }}\nprint_warning() {{ :; }}\nprint_info() {{ :; }}\nrun_sudo() {{ \"$@\"; }}\nrollback_install() {{ {rollback}\ncleanup_on_exit() {{ {cleanup}\ntrap cleanup_on_exit EXIT\nexit 130"
    );
    let status = Command::new("bash")
        .args(["-c", &harness])
        .env("INSTALL_DIR", &bin)
        .env("TMP_BASE", temporary.path())
        .env("PREV_BIN_BACKUP", temporary.path().join("old"))
        .env("PREV_RECEIPT_BACKUP", temporary.path().join("receipt"))
        .env("ROLLBACK_READY", "true")
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(130));
    assert_eq!(fs::read_to_string(bin.join("ii")).unwrap(), "old");
    assert_eq!(
        fs::read_to_string(bin.join(".ii-install.json")).unwrap(),
        "old receipt"
    );
    assert!(!temporary.path().exists());
}

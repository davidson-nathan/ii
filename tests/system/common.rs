//! System / local lifecycle test harness (opt-in, ignored by default).
//!
//! ## Split of concerns
//!
//! | Kind | Where it runs | Why |
//! |---|---|---|
//! | Native PM (`vim`/`htop`) | Distrobox per distro: `enter --root` + `sudo ii …` | PM needs root; `--root` makes sudo non-interactive (no password prompt) |
//! | Git / URL | **Host machine only**, user mode + **slots** | Cross-platform; no need to matrix Distrobox |
//! | Cross | Plan only | See `dev/plans/distrobox-cross-system-tests.md` |
//!
//! Always invoke the workspace-built `ii` via a **project-relative** path.

use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::time::Instant;

/// Native allowlist (system PM; requires `sudo` inside Distrobox).
pub const NATIVE_PACKAGES: &[&str] = &["vim", "htop"];

/// Slot prefix for host git/url installs (never use default slot).
pub const TEST_SLOT_PREFIX: &str = "ii-system-test";

/// Git package for host slot lifecycle.
pub const HOST_GIT_SPEC: &str = "git:https://github.com/sharkdp/bat";

/// Pinned URL asset for host slot lifecycle (x86_64 linux gnu tarball).
pub const HOST_URL_SPEC: &str =
    "url:https://github.com/sharkdp/bat/releases/download/v0.25.0/bat-v0.25.0-x86_64-unknown-linux-gnu.tar.gz";

/// Stable package name for the URL install (cleanup via `name@slot`).
pub const HOST_URL_NAME: &str = "bat-url-test";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterMode {
    /// Privileged: `distrobox enter --root <name> -- sudo <cmd>`.
    /// `--root` alone does not make the process root; `sudo` does. With
    /// Distrobox `--root`, sudo typically does not prompt for a password.
    Root,
}

#[derive(Debug, Clone)]
pub struct DistroTarget {
    pub name: &'static str,
    pub distrobox_name: &'static str,
    pub package_manager: &'static str,
}

pub fn native_targets() -> Vec<DistroTarget> {
    vec![
        DistroTarget {
            name: "debian",
            distrobox_name: "debian",
            package_manager: "apt",
        },
        DistroTarget {
            name: "ubuntu",
            distrobox_name: "ubuntu",
            package_manager: "apt",
        },
        DistroTarget {
            name: "arch",
            distrobox_name: "archlinux",
            package_manager: "pacman",
        },
        DistroTarget {
            name: "fedora",
            distrobox_name: "fedora",
            package_manager: "dnf",
        },
    ]
}

pub fn find_native_target(name: &str) -> Option<DistroTarget> {
    native_targets().into_iter().find(|t| t.name == name)
}

pub fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Project-relative path to the built `ii` (e.g. `target/debug/ii`).
pub fn built_ii_relative() -> Result<PathBuf, String> {
    let root = project_root()
        .canonicalize()
        .map_err(|e| format!("canonicalize project root: {e}"))?;

    let abs = if let Some(p) = std::env::var_os("CARGO_BIN_EXE_ii") {
        PathBuf::from(p)
    } else {
        let debug = root.join("target/debug/ii");
        let release = root.join("target/release/ii");
        if debug.is_file() {
            debug
        } else if release.is_file() {
            release
        } else {
            return Err(
                "no built ii found: run `cargo build --features cli,output-capture` so target/debug/ii exists"
                    .into(),
            );
        }
    };

    let abs = abs
        .canonicalize()
        .map_err(|e| format!("canonicalize ii binary: {e}"))?;
    abs.strip_prefix(&root)
        .map(|p| p.to_path_buf())
        .map_err(|_| {
            format!(
                "built ii {} is outside project root {}",
                abs.display(),
                root.display()
            )
        })
}

fn container_listed(list_stdout: &str, name: &str) -> bool {
    for line in list_stdout.lines() {
        let parts: Vec<_> = line.split('|').map(str::trim).collect();
        if parts.len() >= 2 && parts[1] == name {
            return true;
        }
    }
    false
}

pub fn validate_target(target: &DistroTarget) -> Result<(), String> {
    if target.distrobox_name.is_empty() || target.distrobox_name == "host" {
        return Err("refusing host or empty Distrobox target".into());
    }
    let status = Command::new("distrobox")
        .args(["list"])
        .output()
        .map_err(|e| format!("distrobox not available: {e}"))?;
    if !status.status.success() {
        return Err("distrobox list failed".into());
    }
    let stdout = String::from_utf8_lossy(&status.stdout);
    if !container_listed(&stdout, target.distrobox_name) {
        return Err(format!(
            "container {:?} not found in `distrobox list` (create it first; see dev/docs/distrobox-system-tests.md)",
            target.distrobox_name
        ));
    }
    Ok(())
}

pub fn test_slot(kind: &str) -> String {
    format!("{TEST_SLOT_PREFIX}-{kind}-{}", std::process::id())
}

/// Interactive confirmation for Distrobox **native** tests (TTY or `II_SYSTEM_TEST_YES=1`).
pub fn confirm_native_system_test_run() -> Result<(), String> {
    static ONCE: OnceLock<Result<(), String>> = OnceLock::new();
    ONCE.get_or_init(|| confirm_native_system_test_run_inner())
        .clone()
}

fn confirm_native_system_test_run_inner() -> Result<(), String> {
    if std::env::var_os("II_SYSTEM_TEST_YES").is_some() {
        return Ok(());
    }

    let msg = "\
================================================================================
 ii Distrobox NATIVE system tests (local, interactive)
================================================================================
 These tests install real packages with the container package manager.

  - Mode:  distrobox enter --root <container> -- sudo target/debug/ii …
  - --root does NOT replace sudo; it makes sudo non-interactive (no password)
  - Allowlist only:  vim, htop
  - Containers (must already exist): debian, ubuntu, archlinux, fedora
  - Binary: workspace build (e.g. target/debug/ii), never PATH

 Git/URL tests do NOT use Distrobox (they run on this host with slots).
 Cross install Distrobox tests are not implemented yet.

 Type 'y' or 'yes' to continue, anything else to abort.
================================================================================
";

    if !io::stdin().is_terminal() {
        return Err(
            "native system tests need a TTY for confirmation, or set II_SYSTEM_TEST_YES=1".into(),
        );
    }

    let mut out = io::stderr();
    let _ = writeln!(out, "{msg}");
    let _ = write!(out, "Continue? [y/N]: ");
    let _ = out.flush();

    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(|e| format!("read confirmation: {e}"))?;
    let ans = line.trim().to_ascii_lowercase();
    if ans == "y" || ans == "yes" {
        Ok(())
    } else {
        Err("native system tests aborted by user".into())
    }
}

fn log_step(msg: &str) {
    let mut err = io::stderr();
    let _ = writeln!(err, "[ii-system-test] {msg}");
    let _ = err.flush();
}

/// Run a command inside Distrobox (project-root cwd).
///
/// For [`EnterMode::Root`]:
/// `distrobox enter --root -T <name> -- sudo <args…>`
///
/// - `--root`: Distrobox rootful context (sudo without password in typical setups)
/// - `-T` / `--no-tty`: avoid TTY attach hangs on a second enter in the same test
/// - `sudo`: actual elevated privileges for dnf/apt/pacman
/// - stdin is **null** so a PM prompt cannot block forever if `-y` is missing
/// - stdout/stderr are inherited for live progress with `--nocapture`
pub fn distrobox_exec(
    target: &DistroTarget,
    mode: EnterMode,
    args: &[&str],
) -> Result<Output, String> {
    validate_target(target)?;
    let mut cmd = Command::new("distrobox");
    cmd.current_dir(project_root());
    cmd.arg("enter");
    if mode == EnterMode::Root {
        cmd.arg("--root");
    }
    // Critical: without -T, a second enter in the same cargo test often hangs
    // after the first session (install) finishes, so remove never runs.
    cmd.arg("--no-tty");
    cmd.arg(target.distrobox_name).arg("--");
    // Privilege for package ops: always sudo under Root mode (not optional).
    let full_args: Vec<&str> = match mode {
        EnterMode::Root => {
            let mut v = Vec::with_capacity(args.len() + 1);
            v.push("sudo");
            v.extend_from_slice(args);
            v
        }
    };
    cmd.args(&full_args);
    // Do not inherit stdin: a stuck "Is this ok [y/N]" or distrobox TTY wait
    // otherwise freezes the suite with no obvious progress.
    cmd.stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());

    log_step(&format!(
        "START distrobox enter --root --no-tty {} -- {}  (cwd={})",
        target.distrobox_name,
        full_args.join(" "),
        project_root().display()
    ));
    let started = Instant::now();
    let status = cmd
        .status()
        .map_err(|e| format!("failed to exec in distrobox: {e}"))?;
    log_step(&format!(
        "DONE  distrobox enter --root --no-tty {} -- {}  exit={:?} elapsed={:.1}s",
        target.distrobox_name,
        full_args.join(" "),
        status.code(),
        started.elapsed().as_secs_f64()
    ));

    // Stdio was inherited; synthesize Output for callers that check success.
    Ok(Output {
        status,
        stdout: Vec::new(),
        stderr: Vec::new(),
    })
}

pub fn ensure_ii_visible_root(target: &DistroTarget, ii_rel: &Path) -> Result<(), String> {
    let rel = ii_rel
        .to_str()
        .ok_or_else(|| "ii relative path is not valid UTF-8".to_string())?;
    log_step(&format!(
        "check built ii executable in container {} as {rel}",
        target.distrobox_name
    ));
    let output = distrobox_exec(target, EnterMode::Root, &["test", "-x", rel])?;
    if !output.status.success() {
        return Err(format!(
            "built ii not executable inside {:?} as {:?} (see inherited distrobox output above)",
            target.distrobox_name, rel
        ));
    }
    Ok(())
}

/// Run native install **and** remove in **one** Distrobox session.
///
/// Avoids a second `distrobox enter` (which often hangs or is very slow).
/// Equivalent to:
/// ```text
/// distrobox enter --root --no-tty <box> -- sudo sh -c '
///   set -e
///   test -x target/debug/ii
///   target/debug/ii -y --no-confirm install vim htop
///   target/debug/ii -y --no-confirm remove vim htop
/// '
/// ```
pub fn native_install_remove_one_session(
    target: &DistroTarget,
    ii_rel: &Path,
) -> Result<Output, String> {
    let ii = ii_rel
        .to_str()
        .ok_or_else(|| "ii relative path is not valid UTF-8".to_string())?;
    let pkgs = NATIVE_PACKAGES.join(" ");
    // Single shell session: check binary, install, remove. set -e aborts on failure.
    // Progressive markers + unbuffered-ish status so a hang is attributable.
    // `stdbuf` is optional (GNU coreutils); fall back to bare ii.
    let script = format!(
        r#"set -e
echo "[ii-system-test] (inside box) check {ii}"
test -x {ii}
echo "[ii-system-test] (inside box) euid=$(id -u) whoami=$(whoami 2>/dev/null || true)"
echo "[ii-system-test] (inside box) INSTALL {pkgs}"
{ii} -y --no-confirm install {pkgs}
echo "[ii-system-test] (inside box) install finished"
echo "[ii-system-test] (inside box) REMOVE {pkgs} (expect dnf/apt output next)"
# Prefer line-buffered stdio so a stuck PM still shows partial output.
if command -v stdbuf >/dev/null 2>&1; then
  stdbuf -oL -eL {ii} -y --no-confirm remove {pkgs}
else
  {ii} -y --no-confirm remove {pkgs}
fi
echo "[ii-system-test] (inside box) remove finished"
echo "[ii-system-test] (inside box) lifecycle OK"
"#
    );

    log_step(&format!(
        "ONE SESSION on {}: install+remove {:?} with {}",
        target.distrobox_name, NATIVE_PACKAGES, ii
    ));
    // sudo sh -c '<script>'
    distrobox_exec(target, EnterMode::Root, &["sh", "-c", &script])
}

/// Run the built `ii` on the **host** (cwd = project root). Stdio inherited.
pub fn host_ii(ii_rel: &Path, args: &[&str]) -> Result<Output, String> {
    let rel = ii_rel
        .to_str()
        .ok_or_else(|| "ii relative path is not valid UTF-8".to_string())?;
    log_step(&format!("START host {rel} {}", args.join(" ")));
    let started = Instant::now();
    let status = Command::new(rel)
        .args(args)
        .current_dir(project_root())
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|e| format!("failed to run host ii: {e}"))?;
    log_step(&format!(
        "DONE  host {rel} {}  exit={:?} elapsed={:.1}s",
        args.join(" "),
        status.code(),
        started.elapsed().as_secs_f64()
    ));
    Ok(Output {
        status,
        stdout: Vec::new(),
        stderr: Vec::new(),
    })
}

pub fn ii_cmd(ii_rel: &Path, rest: &[&str]) -> Result<Vec<String>, String> {
    let bin = ii_rel
        .to_str()
        .ok_or_else(|| "ii relative path is not valid UTF-8".to_string())?
        .to_string();
    let mut args = vec![bin];
    args.extend(rest.iter().map(|s| (*s).to_string()));
    Ok(args)
}

/// `target/debug/ii -y --no-confirm install vim htop`
///
/// Global flags come **before** the subcommand so clap always applies them
/// (trailing `-y` after package names is unreliable).
pub fn native_install_args(ii_rel: &Path) -> Result<Vec<String>, String> {
    let bin = ii_rel
        .to_str()
        .ok_or_else(|| "ii relative path is not valid UTF-8".to_string())?
        .to_string();
    let mut args = vec![
        bin,
        "-y".to_string(),
        "--no-confirm".to_string(),
        "install".to_string(),
    ];
    args.extend(NATIVE_PACKAGES.iter().map(|s| (*s).to_string()));
    Ok(args)
}

/// `target/debug/ii -y --no-confirm remove vim htop`
pub fn native_remove_args(ii_rel: &Path) -> Result<Vec<String>, String> {
    let bin = ii_rel
        .to_str()
        .ok_or_else(|| "ii relative path is not valid UTF-8".to_string())?
        .to_string();
    let mut args = vec![
        bin,
        "-y".to_string(),
        "--no-confirm".to_string(),
        "remove".to_string(),
    ];
    args.extend(NATIVE_PACKAGES.iter().map(|s| (*s).to_string()));
    Ok(args)
}

pub fn format_output(label: &str, out: &Output) -> String {
    format!(
        "{label}: status={:?}\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

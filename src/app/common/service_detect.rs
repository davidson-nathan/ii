//! Post-install detection of packages that ship a system service.
//!
//! Detection uses **what the package already installed**, not ii-specific
//! config and not guesswork against unrelated units on the machine:
//!
//! 1. Ask the package manager which files the package owns
//!    (`dpkg -L` / `rpm -ql` / `pacman -Ql`)
//! 2. Or walk an extract/install tree (tar/git/url/AppImage)
//! 3. Keep enableable long-running daemons (`[Install]`, not oneshot/templates)
//!
//! UX matches desktop entries: **prompt interactively** whether to enable and
//! start each unit. On yes, ii runs `systemctl enable --now` (with sudo when
//! needed). On no, install continues without enabling. Already-active units
//! stay silent. Honors `-y` / `--no-confirm` via [`PromptBehavior`].

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cli::output::Output;
use crate::cli::prompts::{Prompt, PromptBehavior};
use crate::core::errors::{IiError, Result};
use crate::security::Security;

/// A system service the package ships and the user may need to enable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequiredService {
    /// Unit name including `.service` suffix
    pub unit: String,
    /// Absolute path to the unit file on disk (when known)
    pub unit_path: Option<PathBuf>,
}

/// Result of scanning a package for shipped system services.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceDependencyHint {
    pub package_name: String,
    pub services: Vec<RequiredService>,
}

/// Directories systemd searches for system units (and where PM packages drop them).
pub const SYSTEM_UNIT_DIRS: &[&str] = &[
    "/usr/lib/systemd/system",
    "/lib/systemd/system",
    "/etc/systemd/system",
    "/usr/local/lib/systemd/system",
];

/// Detect system services shipped by an installed package.
///
/// `pkg_type_hint` narrows which inventory tool to try first (`deb` / `rpm` /
/// `zst`). When `None`, common package managers are tried in order.
///
/// Returns `None` when the package owns no enableable system service units
/// (unrelated packages stay silent). Never starts or enables units.
pub fn detect_service_dependencies(
    package_name: &str,
    pkg_type_hint: Option<&str>,
) -> Option<ServiceDependencyHint> {
    let package_name = strip_install_spec(package_name);
    if package_name.is_empty() {
        return None;
    }

    let unit_paths = list_package_system_service_files(package_name, pkg_type_hint);
    classify_owned_units(package_name, unit_paths)
}

/// Detect services by scanning unit files under an install tree.
///
/// Used when ii extracts a package itself (tar/git/url) and units may live
/// under the install directory rather than the system package database.
pub fn detect_from_install_tree(
    package_name: &str,
    install_dir: &Path,
) -> Option<ServiceDependencyHint> {
    let package_name = strip_install_spec(package_name);
    if package_name.is_empty() || !install_dir.is_dir() {
        return None;
    }

    let mut paths = Vec::new();
    collect_service_files_under(install_dir, &mut paths, 0);
    classify_owned_units(package_name, paths)
}

fn classify_owned_units(
    package_name: &str,
    unit_paths: Vec<PathBuf>,
) -> Option<ServiceDependencyHint> {
    let mut services = Vec::new();
    let mut seen = HashSet::new();

    for path in unit_paths {
        let Some(unit) = unit_name_from_path(&path) else {
            continue;
        };
        if !seen.insert(unit.clone()) {
            continue;
        }
        if !is_enableable_daemon_unit(&path, &unit) {
            continue;
        }
        if unit_is_active(&unit) {
            continue;
        }
        services.push(RequiredService {
            unit,
            unit_path: Some(path),
        });
    }

    // Prefer a small, useful set (primary daemon first)
    services.sort_by_key(|a| rank_unit(&a.unit, package_name));
    services.truncate(3);

    if services.is_empty() {
        None
    } else {
        Some(ServiceDependencyHint {
            package_name: package_name.to_string(),
            services,
        })
    }
}

/// Detect PM-owned services and interactively offer to enable/start them.
///
/// Uses package-manager file inventory (native/cross packages). Silent when
/// no enableable units are found.
pub fn notify_if_service_required(
    package_name: &str,
    pkg_type_hint: Option<&str>,
    prompt_behavior: PromptBehavior,
    out: &Output,
) {
    if let Some(hint) = detect_service_dependencies(package_name, pkg_type_hint) {
        let _ = offer_enable_services(&hint, prompt_behavior, out);
    }
}

/// Detect services under an extract tree and interactively offer enable/start.
///
/// For tar/git/url/AppImage installs. On accept, unit files that are not yet
/// on the system unit path are installed to `/etc/systemd/system/` first.
pub fn notify_if_service_required_from_tree(
    package_name: &str,
    install_dir: &Path,
    prompt_behavior: PromptBehavior,
    out: &Output,
) {
    if let Some(hint) = detect_from_install_tree(package_name, install_dir) {
        let _ = offer_enable_services(&hint, prompt_behavior, out);
    }
}

/// Interactive offers for every package in a native batch install.
pub fn notify_services_for_packages(
    packages: &[String],
    pkg_type_hint: Option<&str>,
    prompt_behavior: PromptBehavior,
    out: &Output,
) {
    for package in packages {
        notify_if_service_required(package, pkg_type_hint, prompt_behavior, out);
    }
}

/// Prompt per unit (desktop-entry style) and enable/start on yes.
///
/// * Default answer is **yes** (service is usually required for the app to work)
/// * `-y` / `--no-confirm` auto-accepts
/// * Failures to enable are warnings; they do not fail the install
pub fn offer_enable_services(
    hint: &ServiceDependencyHint,
    prompt_behavior: PromptBehavior,
    out: &Output,
) -> Result<()> {
    if hint.services.is_empty() {
        return Ok(());
    }

    out.info(format!(
        "Package '{}' ships system service(s) that may need to be running.",
        hint.package_name
    ));

    let mut any_accepted = false;
    for service in &hint.services {
        let needs_sudo = !Security::is_root();
        let prompt_msg = if needs_sudo {
            format!(
                "Enable and start '{}' for '{}'? (requires sudo)",
                service.unit, hint.package_name
            )
        } else {
            format!(
                "Enable and start '{}' for '{}'?",
                service.unit, hint.package_name
            )
        };
        let prompt = Prompt::new(prompt_msg).default_yes();
        let should_enable = match prompt.ask_behavior(prompt_behavior) {
            Ok(v) => v,
            Err(e) => {
                // Non-interactive without -y: skip enabling rather than fail install
                tracing::debug!("Service enable prompt skipped: {}", e);
                out.print(format!(
                    "    Skipped enabling {} (non-interactive; use -y to auto-enable).",
                    service.unit
                ));
                continue;
            }
        };

        if !should_enable {
            out.print(format!("    Skipped enabling {}.", service.unit));
            continue;
        }

        any_accepted = true;
        match enable_and_start_service(service, out) {
            Ok(()) => {
                out.success(format!("Enabled and started {}", service.unit));
            }
            Err(e) => {
                out.warning(format!(
                    "Could not enable {}: {}. You can retry later with: sudo systemctl enable --now {}",
                    service.unit, e, service.unit
                ));
            }
        }
    }

    if any_accepted {
        // Best-effort: reload once after changes (also done inside enable)
        let _ = systemctl_daemon_reload();
    }

    Ok(())
}

/// Install unit onto the system path if needed, then `systemctl enable --now`.
fn enable_and_start_service(service: &RequiredService, out: &Output) -> Result<()> {
    if let Some(ref path) = service.unit_path {
        ensure_unit_on_system_path(path, &service.unit, out)?;
    }

    systemctl_daemon_reload()?;
    systemctl_enable_now(&service.unit)?;
    Ok(())
}

/// If the unit only lives under an extract tree, copy it to `/etc/systemd/system/`.
fn ensure_unit_on_system_path(source: &Path, unit_name: &str, out: &Output) -> Result<()> {
    if !source.is_file() {
        return Ok(());
    }

    // Already on a path systemd searches
    for dir in SYSTEM_UNIT_DIRS {
        let candidate = Path::new(dir).join(unit_name);
        if candidate.exists() {
            return Ok(());
        }
        // Source is already under a system unit dir
        if source.starts_with(dir) {
            return Ok(());
        }
    }

    let dest_dir = Path::new("/etc/systemd/system");
    let dest = dest_dir.join(unit_name);
    out.print(format!("    Installing unit file to {}...", dest.display()));

    if Security::is_root() {
        std::fs::create_dir_all(dest_dir).map_err(IiError::IoError)?;
        std::fs::copy(source, &dest).map_err(IiError::IoError)?;
    } else {
        if !Security::command_available("sudo") {
            return Err(IiError::PrivilegeToolMissing {
                tool: "sudo".to_string(),
                context: format!(
                    "Need sudo to install unit {} to {}",
                    unit_name,
                    dest.display()
                ),
            });
        }
        let status = Command::new("sudo")
            .args(["mkdir", "-p"])
            .arg(dest_dir.as_os_str())
            .status()
            .map_err(IiError::IoError)?;
        if !status.success() {
            return Err(IiError::SudoExecutionFailed(format!(
                "sudo mkdir -p {} failed",
                dest_dir.display()
            )));
        }
        let status = Command::new("sudo")
            .arg("cp")
            .arg(source.as_os_str())
            .arg(dest.as_os_str())
            .status()
            .map_err(IiError::IoError)?;
        if !status.success() {
            return Err(IiError::SudoExecutionFailed(format!(
                "sudo cp {} {} failed",
                source.display(),
                dest.display()
            )));
        }
    }

    Ok(())
}

fn systemctl_daemon_reload() -> Result<()> {
    run_systemctl(&["daemon-reload"])
}

fn systemctl_enable_now(unit: &str) -> Result<()> {
    run_systemctl(&["enable", "--now", unit])
}

fn run_systemctl(args: &[&str]) -> Result<()> {
    if !Security::command_available("systemctl") {
        return Err(IiError::PackageOperationFailed(
            "systemctl not available; cannot enable services".to_string(),
        ));
    }

    let status = if Security::is_root() {
        Command::new("systemctl")
            .args(args)
            .status()
            .map_err(IiError::IoError)?
    } else {
        if !Security::command_available("sudo") {
            return Err(IiError::PrivilegeToolMissing {
                tool: "sudo".to_string(),
                context: "Need sudo to run systemctl as non-root".to_string(),
            });
        }
        let mut cmd = Command::new("sudo");
        cmd.arg("systemctl");
        for a in args {
            cmd.arg(a);
        }
        cmd.status().map_err(IiError::IoError)?
    };

    if !status.success() {
        return Err(IiError::PackageOperationFailed(format!(
            "systemctl {} failed (exit {:?})",
            args.join(" "),
            status.code()
        )));
    }
    Ok(())
}

/// True when the unit file looks like a long-running daemon meant to be enabled.
///
/// Based on FreeDesktop/systemd unit content the package already shipped:
/// - must be a non-template `.service`
/// - must not be `Type=oneshot` / `Type=idle` helper jobs
/// - must have an `[Install]` section (otherwise `enable` is not intended)
pub fn is_enableable_daemon_unit(path: &Path, unit: &str) -> bool {
    if unit.is_empty() || unit.contains('@') || !unit.ends_with(".service") {
        return false;
    }

    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => {
            // File listed by PM but not readable yet: keep if name is a service
            return unit.ends_with(".service") && !unit.contains('@');
        }
    };

    if unit_type_is_oneshot_or_helper(&content) {
        return false;
    }
    if !unit_has_install_section(&content) {
        return false;
    }
    true
}

/// Parse `Type=` from a unit file body. Helpers/oneshots are not "enable --now" daemons.
pub fn unit_type_is_oneshot_or_helper(content: &str) -> bool {
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("Type=") {
            let t = rest.trim().to_ascii_lowercase();
            return matches!(t.as_str(), "oneshot" | "idle");
        }
    }
    false
}

/// Units without `[Install]` are not meant for `systemctl enable`.
pub fn unit_has_install_section(content: &str) -> bool {
    content.lines().any(|line| line.trim() == "[Install]")
}

fn unit_name_from_path(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    if name.ends_with(".service") && !name.contains('@') {
        Some(name.to_string())
    } else {
        None
    }
}

fn strip_install_spec(spec: &str) -> &str {
    let mut s = spec.trim();
    // Local file paths: use file stem heuristics later via PM; strip prefix only
    for prefix in [
        "deb:", "rpm:", "zst:", "tar:", "tarball:", "git:", "url:", "sys:", "native:",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
            break;
        }
    }
    // Path to .deb/.rpm: use filename stem as package name fallback is weak;
    // callers should pass the installed package name when known.
    if s.contains('/') {
        if let Some(file) = s.rsplit('/').next() {
            s = file
                .trim_end_matches(".deb")
                .trim_end_matches(".rpm")
                .trim_end_matches(".pkg.tar.zst");
            // deb versions: name_1.2.3_amd64 -> name
            if let Some((name, _)) = s.split_once('_') {
                s = name;
            }
        }
    }
    if let Some((name, _)) = s.split_once('@') {
        name
    } else {
        s
    }
}

/// Lower rank = better primary daemon candidate.
fn rank_unit(unit: &str, package_name: &str) -> i32 {
    let base = unit.trim_end_matches(".service").to_ascii_lowercase();
    let pkg = package_name.to_ascii_lowercase().replace('_', "-");
    if base == pkg {
        return 0;
    }
    if base.starts_with(&pkg) || pkg.starts_with(&base) {
        return 1;
    }
    if base.contains("daemon") {
        return 2;
    }
    3
}

fn list_package_system_service_files(
    package_name: &str,
    pkg_type_hint: Option<&str>,
) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for stdout in package_file_list_stdout(package_name, pkg_type_hint) {
        for line in String::from_utf8_lossy(&stdout).lines() {
            let path_str = normalize_pm_file_line(line);
            if !is_system_service_path(path_str) {
                continue;
            }
            paths.push(PathBuf::from(path_str));
        }
    }
    paths.sort();
    paths.dedup();
    paths
}

fn is_system_service_path(path: &str) -> bool {
    path.ends_with(".service")
        && path.contains("/systemd/system/")
        && !path.contains("/systemd/user/")
        && !path.contains('@')
}

/// pacman -Ql prints `pkgname /path`; dpkg/rpm print bare paths.
fn normalize_pm_file_line(line: &str) -> &str {
    let line = line.trim();
    if line.starts_with('/') {
        return line;
    }
    // "pkgname /absolute/path"
    if let Some((left, right)) = line.split_once(' ') {
        if right.starts_with('/') {
            return right.trim();
        }
        // rare: only package name token before path without leading slash check
        let _ = left;
    }
    line
}

fn package_file_list_stdout(package_name: &str, pkg_type_hint: Option<&str>) -> Vec<Vec<u8>> {
    let mut cmds: Vec<(&str, Vec<String>)> = Vec::new();
    let name = package_name.to_string();

    match pkg_type_hint {
        Some("deb") => {
            cmds.push(("dpkg", vec!["-L".into(), name.clone()]));
            // Arch cross-converts DEB → pacman package; fall back to pacman inventory.
            cmds.push(("pacman", vec!["-Ql".into(), name.clone()]));
        }
        Some("rpm") => {
            cmds.push(("rpm", vec!["-ql".into(), name.clone()]));
            // Arch cross-converts RPM → pacman package; fall back to pacman inventory.
            cmds.push(("pacman", vec!["-Ql".into(), name.clone()]));
        }
        Some("zst") => cmds.push(("pacman", vec!["-Ql".into(), name.clone()])),
        _ => {
            cmds.push(("dpkg", vec!["-L".into(), name.clone()]));
            cmds.push(("rpm", vec!["-ql".into(), name.clone()]));
            cmds.push(("pacman", vec!["-Ql".into(), name]));
        }
    }

    let mut results = Vec::new();
    for (bin, args) in cmds {
        if let Ok(output) = Command::new(bin).args(&args).output() {
            if output.status.success() && !output.stdout.is_empty() {
                results.push(output.stdout);
                // One successful inventory tool is enough
                break;
            }
        }
    }
    results
}

fn collect_service_files_under(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    // Bounded walk for extracted trees (avoid deep vendor trees)
    if depth > 6 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            // Prefer paths that look like systemd unit dirs
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name == "systemd"
                || name == "system"
                || name == "lib"
                || name == "usr"
                || name == "etc"
                || depth < 3
            {
                collect_service_files_under(&path, out, depth + 1);
            }
        } else if path.extension().and_then(|e| e.to_str()) == Some("service") {
            // Accept unit files anywhere under the tree (some packages ship them
            // under share/ or lib/ before a postinst copies them)
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if !name.contains('@') {
                    out.push(path);
                }
            }
        }
    }
}

/// Returns true if systemctl reports the unit as active.
///
/// If systemctl is missing or errors, treat as not active so we still show
/// the message when a unit file exists.
fn unit_is_active(unit: &str) -> bool {
    Command::new("systemctl")
        .args(["is-active", "--quiet", unit])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn write_unit(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, body).unwrap();
        path
    }

    #[test]
    fn package_owned_daemon_with_install_is_enableable() {
        let temp = TempDir::new().unwrap();
        let path = write_unit(
            temp.path(),
            "mullvad-daemon.service",
            "[Unit]\nDescription=Mullvad\n\n[Service]\nType=notify\nExecStart=/usr/bin/mullvad-daemon\n\n[Install]\nWantedBy=multi-user.target\n",
        );
        assert!(is_enableable_daemon_unit(&path, "mullvad-daemon.service"));
    }

    #[test]
    fn oneshot_units_are_not_enableable_daemons() {
        let temp = TempDir::new().unwrap();
        let path = write_unit(
            temp.path(),
            "pkg-setup.service",
            "[Unit]\nDescription=setup\n\n[Service]\nType=oneshot\nExecStart=/bin/true\n\n[Install]\nWantedBy=multi-user.target\n",
        );
        assert!(!is_enableable_daemon_unit(&path, "pkg-setup.service"));
    }

    #[test]
    fn units_without_install_section_are_skipped() {
        let temp = TempDir::new().unwrap();
        let path = write_unit(
            temp.path(),
            "internal.service",
            "[Unit]\nDescription=internal\n\n[Service]\nType=simple\nExecStart=/bin/sleep 1\n",
        );
        assert!(!is_enableable_daemon_unit(&path, "internal.service"));
    }

    #[test]
    fn templates_are_rejected() {
        assert!(unit_name_from_path(Path::new("/lib/systemd/system/getty@.service")).is_none());
    }

    #[test]
    fn classify_owned_units_from_temp_files() {
        let temp = TempDir::new().unwrap();
        let daemon = write_unit(
            temp.path(),
            "demo-daemon.service",
            "[Unit]\nDescription=demo\n\n[Service]\nType=simple\nExecStart=/usr/bin/demo\n\n[Install]\nWantedBy=multi-user.target\n",
        );
        let oneshot = write_unit(
            temp.path(),
            "demo-setup.service",
            "[Unit]\nDescription=setup\n\n[Service]\nType=oneshot\nExecStart=/bin/true\n\n[Install]\nWantedBy=multi-user.target\n",
        );

        let hint = classify_owned_units("demo", vec![daemon, oneshot]).unwrap();
        assert_eq!(hint.package_name, "demo");
        assert_eq!(hint.services.len(), 1);
        assert_eq!(hint.services[0].unit, "demo-daemon.service");
    }

    #[test]
    fn detect_unknown_package_is_silent() {
        assert!(detect_service_dependencies("zz-ii-nonexistent-pkg-xyz", None).is_none());
    }

    #[test]
    fn detect_from_install_tree_finds_shipped_unit() {
        let temp = TempDir::new().unwrap();
        let systemd = temp.path().join("usr/lib/systemd/system");
        fs::create_dir_all(&systemd).unwrap();
        write_unit(
            &systemd,
            "treeapp.service",
            "[Unit]\nDescription=tree\n\n[Service]\nType=simple\nExecStart=/opt/treeapp/bin\n\n[Install]\nWantedBy=multi-user.target\n",
        );

        let hint = detect_from_install_tree("treeapp", temp.path()).unwrap();
        assert_eq!(hint.services[0].unit, "treeapp.service");
    }

    #[test]
    fn system_service_path_filter() {
        assert!(is_system_service_path(
            "/usr/lib/systemd/system/foo.service"
        ));
        assert!(!is_system_service_path("/usr/lib/systemd/user/foo.service"));
        assert!(!is_system_service_path("/usr/bin/foo"));
        assert!(!is_system_service_path(
            "/lib/systemd/system/getty@.service"
        ));
    }

    #[test]
    fn normalize_pm_lines() {
        assert_eq!(
            normalize_pm_file_line("/lib/systemd/system/x.service"),
            "/lib/systemd/system/x.service"
        );
        assert_eq!(
            normalize_pm_file_line("mullvad-vpn /usr/lib/systemd/system/mullvad-daemon.service"),
            "/usr/lib/systemd/system/mullvad-daemon.service"
        );
    }

    #[test]
    fn strip_specs() {
        assert_eq!(strip_install_spec("deb:mullvad-vpn"), "mullvad-vpn");
        assert_eq!(strip_install_spec("nginx@default"), "nginx");
    }

    #[test]
    fn offer_enable_skips_empty() {
        let out = Output::new();
        let hint = ServiceDependencyHint {
            package_name: "demo".into(),
            services: vec![],
        };
        assert!(offer_enable_services(&hint, PromptBehavior::default(), &out).is_ok());
    }
}

//! Arch Linux backend for cross-format package installation
//!
//! This backend provides full support for installing DEB, RPM, and ZST packages
//! on Arch Linux and its derivatives (Manjaro, EndeavourOS).
//!
//! ## Installation Strategy
//!
//! - **DEB → Arch**: Extract DEB contents, generate PKGBUILD, build with makepkg, install with pacman
//! - **RPM → Arch**: Extract RPM contents, generate PKGBUILD, build with makepkg, install with pacman
//! - **ZST → Arch**: Native installation with pacman -U
//!
//! ## Conversion Process
//!
//! 1. Download the foreign package (DEB/RPM)
//! 2. Extract package contents to a temporary directory
//! 3. Generate a PKGBUILD file with appropriate metadata
//! 4. Build the package using makepkg (with proper privilege dropping)
//! 5. Install the resulting .pkg.tar.zst with pacman -U
//!
//! ## Advantages Over debtap
//!
//! - No external dependencies (debtap is not required)
//! - Full control over the conversion process
//! - Proper privilege handling (drops to non-root for building)
//! - Consistent with the repository installation flow

use super::CrossDistroBackend;
use crate::cli::prompts::{Prompt, PromptBehavior};
use crate::cli::output::Output;
use crate::config::{Config, RepoConfig};
use crate::core::errors::{IiError, Result};
use crate::core::models::package_info::PackageInfo;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// Install a local Arch package with `pacman -U`.
///
/// File ownership conflicts are resolved from pacman's real "owned by" data
/// (not guessed related names). Same-name packages get version-aware options.
fn pacman_install_local(
    package_path: &Path,
    package_name: &str,
    package_version: &str,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    let out = Output::new();
    crate::cli::render::non_native::phase(
        &out,
        crate::cli::render::non_native::OpPhase::Installing,
        Some("with pacman"),
    );

    // Same package already installed: offer reinstall / update / cancel first.
    if let Some(installed_ver) = pacman_query_version(package_name) {
        if !handle_same_package_prompt(
            package_name,
            package_version,
            &installed_ver,
            prompt_behavior,
            &out,
        )? {
            return Err(IiError::AbortedByUser);
        }
    }

    match pacman_u(package_path, false) {
        Ok(()) => Ok(()),
        Err(e) => {
            let detail = e.to_string();
            if !is_pacman_file_conflict(&detail) {
                return Err(e);
            }

            let owners = parse_conflicting_package_owners(&detail);
            // Owners that are not the package we are installing.
            let foreign_owners: Vec<String> = owners
                .into_iter()
                .filter(|o| o != package_name)
                .collect();

            resolve_file_ownership_conflict(
                package_path,
                package_name,
                package_version,
                &foreign_owners,
                prompt_behavior,
                &out,
            )
        }
    }
}

/// Prompt when the same package name is already installed.
/// Returns Ok(true) to continue install, Ok(false) if user cancelled.
fn handle_same_package_prompt(
    package_name: &str,
    new_version: &str,
    installed_version: &str,
    prompt_behavior: PromptBehavior,
    out: &Output,
) -> Result<bool> {
    let cmp = vercmp(new_version, installed_version);
    let (headline, options, default_idx) = match cmp {
        0 => (
            format!(
                "Package '{}' {} is already installed (same version).",
                package_name, installed_version
            ),
            vec![
                "Reinstall / overwrite files".to_string(),
                "Cancel".to_string(),
            ],
            0usize,
        ),
        n if n > 0 => (
            format!(
                "Package '{}' is installed as {}. New package is {} (update).",
                package_name, installed_version, new_version
            ),
            vec![
                format!("Update to {}", new_version),
                "Cancel".to_string(),
            ],
            0usize,
        ),
        _ => (
            format!(
                "Package '{}' is installed as {}. New package is {} (older).",
                package_name, installed_version, new_version
            ),
            vec![
                format!("Downgrade / overwrite with {}", new_version),
                "Cancel".to_string(),
            ],
            1usize, // default cancel for downgrade
        ),
    };

    out.warning(headline);
    // `-y` always continues (index 0). Interactive downgrade defaults to cancel.
    let choice = if prompt_behavior.assumes_yes() {
        0
    } else {
        Prompt::new("What do you want to do?")
            .select_behavior(&options, prompt_behavior, default_idx)?
    };

    if choice >= options.len() - 1 {
        return Ok(false);
    }
    Ok(true)
}

/// Resolve file conflicts from pacman ownership data.
fn resolve_file_ownership_conflict(
    package_path: &Path,
    package_name: &str,
    package_version: &str,
    foreign_owners: &[String],
    prompt_behavior: PromptBehavior,
    out: &Output,
) -> Result<()> {
    // Ensure cursor is visible and spinner is not covering the prompt.
    crate::infra::cursor::Cursor::show();

    if foreign_owners.is_empty() {
        out.warning(
            "Package files conflict with files already present on the filesystem \
             (not owned by another package, or ownership could not be parsed)."
                .to_string(),
        );
        let proceed = Prompt::new("Overwrite conflicting files and continue install?")
            .default_yes()
            .ask_behavior(prompt_behavior)?;
        if !proceed {
            return Err(IiError::AbortedByUser);
        }
        return pacman_u(package_path, true);
    }

    out.warning(format!(
        "Files are already owned by installed package(s): {}",
        foreign_owners.join(", ")
    ));
    out.info(format!(
        "Installing '{}' {} would replace those files.",
        package_name, package_version
    ));

    let remove_label = if foreign_owners.len() == 1 {
        format!(
            "Remove '{}' and install '{}'",
            foreign_owners[0], package_name
        )
    } else {
        format!(
            "Remove conflicting packages ({}) and install '{}'",
            foreign_owners.join(", "),
            package_name
        )
    };

    let options = vec![
        remove_label,
        format!(
            "Overwrite files and install '{}' (leave {} installed)",
            package_name,
            foreign_owners.join(", ")
        ),
        "Cancel".to_string(),
    ];

    let choice = Prompt::new("How should this conflict be resolved?")
        .select_behavior(&options, prompt_behavior, 0)?;

    match choice {
        0 => {
            out.info(format!(
                "Removing conflicting package(s): {}",
                foreign_owners.join(", ")
            ));
            pacman_remove_packages(foreign_owners)?;
            // Overwrite covers leftover unowned files after -Rdd.
            pacman_u(package_path, true)
        }
        1 => {
            out.info("Installing with file overwrite...".to_string());
            pacman_u(package_path, true)
        }
        _ => Err(IiError::AbortedByUser),
    }
}

/// Build a pacman command: direct when root, via sudo otherwise.
/// Avoids nested `sudo` under `sudo ii`, which can hang waiting for a password.
fn pacman_command(args: &[&str]) -> Command {
    if crate::security::Security::is_root() {
        let mut cmd = Command::new("pacman");
        cmd.args(args);
        cmd
    } else {
        let mut cmd = Command::new("sudo");
        cmd.arg("pacman");
        cmd.args(args);
        cmd
    }
}

fn pacman_u(package_path: &Path, overwrite: bool) -> Result<()> {
    let path_str = package_path
        .to_str()
        .ok_or_else(|| IiError::InvalidPath(package_path.to_path_buf()))?;

    let mut args = vec!["-U", "--noconfirm"];
    if overwrite {
        args.push("--overwrite");
        args.push("*");
    }
    let mut cmd = pacman_command(&args);
    cmd.arg(path_str);
    // Capture for conflict parsing, then replay so the user still sees pacman output.
    run_pacman_capture_and_echo(&mut cmd, "pacman -U")
}

fn pacman_remove_packages(packages: &[String]) -> Result<()> {
    let mut cmd = pacman_command(&["-Rdd", "--noconfirm"]);
    cmd.args(packages);
    run_pacman_capture_and_echo(&mut cmd, "pacman -Rdd (remove conflicting packages)")
}

/// Run pacman, echo stdout/stderr to the terminal, and keep details for error handling.
fn run_pacman_capture_and_echo(cmd: &mut Command, action: &str) -> Result<()> {
    use std::io::Write;

    let output = cmd
        .output()
        .map_err(|e| IiError::CommandFailed(format!("{action} failed: {e}")))?;

    if !output.stdout.is_empty() {
        let _ = std::io::stdout().write_all(&output.stdout);
        let _ = std::io::stdout().flush();
    }
    if !output.stderr.is_empty() {
        let _ = std::io::stderr().write_all(&output.stderr);
        let _ = std::io::stderr().flush();
    }

    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let details = if !stderr.is_empty() { stderr } else { stdout };

    Err(IiError::CommandFailed(format!(
        "{action} failed (exit {:?}){}",
        output.status.code(),
        if details.is_empty() {
            String::new()
        } else {
            format!(": {details}")
        }
    )))
}

/// Query installed version of a package (`pacman -Q`), if present.
fn pacman_query_version(package_name: &str) -> Option<String> {
    let mut cmd = pacman_command(&["-Q", package_name]);
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    // Format: "pkgname version"
    let mut parts = text.split_whitespace();
    let _name = parts.next()?;
    let version = parts.next()?;
    if version.is_empty() {
        None
    } else {
        Some(version.to_string())
    }
}

/// Compare versions using Arch `vercmp` when available; else string equality.
/// Returns negative if a < b, 0 if equal, positive if a > b.
fn vercmp(a: &str, b: &str) -> i32 {
    if a == b {
        return 0;
    }
    let output = Command::new("vercmp").args([a, b]).output();
    if let Ok(out) = output {
        if out.status.success() {
            if let Ok(s) = String::from_utf8(out.stdout) {
                if let Ok(n) = s.trim().parse::<i32>() {
                    return n;
                }
            }
        }
    }
    // Fallback: not equal; treat as "different newer" for messaging.
    1
}

fn is_pacman_file_conflict(detail: &str) -> bool {
    let lower = detail.to_ascii_lowercase();
    lower.contains("conflicting files")
        || lower.contains("exists in filesystem")
        || lower.contains("already owned")
        || lower.contains("failed to commit transaction")
}

/// Parse unique package names from pacman "owned by <pkg>" conflict lines.
fn parse_conflicting_package_owners(detail: &str) -> Vec<String> {
    let mut owners = BTreeSet::new();
    for line in detail.lines() {
        // Summary form: "...owned by installed package(s): foo, bar"
        if let Some(rest) = line
            .split("owned by installed package(s):")
            .nth(1)
            .or_else(|| line.split("already owned by installed package(s):").nth(1))
        {
            for name in rest.split(',') {
                let name = name.trim().trim_end_matches('.');
                if !name.is_empty() && name != "installed" {
                    owners.insert(name.to_string());
                }
            }
            continue;
        }

        // Pacman detail form: "... exists in filesystem (owned by pkgname)"
        if let Some(idx) = line.rfind("(owned by ") {
            let rest = &line[idx + "(owned by ".len()..];
            let name = rest
                .trim()
                .trim_end_matches(')')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim();
            if !name.is_empty() && name != "filesystem" {
                owners.insert(name.to_string());
            }
        } else if let Some(idx) = line.rfind("owned by ") {
            let rest = &line[idx + "owned by ".len()..];
            // Skip the summary phrase handled above.
            if rest.starts_with("installed package") {
                continue;
            }
            let name = rest
                .trim()
                .trim_end_matches(')')
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim();
            if !name.is_empty() && name != "filesystem" && name != "installed" {
                owners.insert(name.to_string());
            }
        }
    }
    owners.into_iter().collect()
}

/// Build with makepkg, or reuse an existing artifact after prompting.
///
/// When a previous run left a `.pkg.tar.zst` in the build dir, makepkg fails
/// with "A package has already been built" unless `-f` is used. Ask first:
/// reuse existing, force rebuild, or cancel. With `-y`, reuse existing.
fn makepkg_build_or_reuse(
    build_dir: &Path,
    package_name: &str,
    package_version: &str,
    prompt_behavior: PromptBehavior,
    out: &Output,
) -> Result<std::path::PathBuf> {
    use crate::builder::MakepkgBuilder;
    use crate::infra::cursor::Cursor;

    let pkgbuild = build_dir.join("PKGBUILD");
    let existing = MakepkgBuilder::find_existing_package(build_dir);

    let force = if let Some(ref existing_path) = existing {
        Cursor::show();
        out.warning(format!(
            "A package has already been built for '{}':\n  {}",
            package_name,
            existing_path.display()
        ));
        if !package_version.is_empty() {
            out.info(format!(
                "Requested version: {}. Choose how to proceed.",
                package_version
            ));
        }

        let options = vec![
            format!(
                "Use existing package and continue install ({})",
                existing_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("package")
            ),
            "Rebuild with force (makepkg -f)".to_string(),
            "Cancel".to_string(),
        ];

        // `-y`: reuse existing (fast path to install / conflict prompts).
        let choice = if prompt_behavior.assumes_yes() {
            0
        } else {
            Prompt::new("A package has already been built. What do you want to do?")
                .select_behavior(&options, prompt_behavior, 0)?
        };

        match choice {
            0 => {
                out.info(format!(
                    "Using existing package: {}",
                    existing_path.display()
                ));
                return Ok(existing_path.clone());
            }
            1 => {
                out.info("Rebuilding package with makepkg -f...".to_string());
                true
            }
            _ => return Err(IiError::AbortedByUser),
        }
    } else {
        false
    };

    crate::cli::render::non_native::phase(
        out,
        crate::cli::render::non_native::OpPhase::Building,
        Some(if force {
            "with makepkg -f"
        } else {
            "with makepkg"
        }),
    );

    MakepkgBuilder::build_force(&pkgbuild, true, force)
}

/// Prefer a non-placeholder name from the install request; otherwise fall back.
fn resolve_package_name(preferred: &str, fallback: impl FnOnce() -> Result<String>) -> Result<String> {
    let preferred = preferred.trim();
    if !crate::backends::cross::foreign_meta::is_placeholder_name(preferred) {
        return Ok(preferred.to_string());
    }
    fallback()
}

/// Seed PackageInfo from caller identity so foreign_meta can prefer repo fields.
fn seed_package_info(
    preferred_name: &str,
    preferred_version: &str,
    package_path: &Path,
    repo_name: &str,
) -> PackageInfo {
    use crate::backends::cross::foreign_meta::{is_placeholder_name, is_placeholder_version};

    let name = if is_placeholder_name(preferred_name) {
        String::new()
    } else {
        preferred_name.trim().to_string()
    };
    let version = if is_placeholder_version(preferred_version) {
        String::new()
    } else {
        preferred_version.trim().to_string()
    };
    let filename = package_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    PackageInfo {
        name,
        version,
        filename,
        sha256: None,
        url: String::new(),
        repo_name: repo_name.to_string(),
        dependencies: Vec::new(),
        install_dir: None,
        launcher_path: None,
        desktop_entry_path: None,
    }
}

/// Build PackageInfo for PKGBUILD generation from resolved foreign metadata.
fn package_info_from_meta(
    package_name: &str,
    meta: &crate::backends::cross::foreign_meta::ForeignPackageMeta,
    local_path: &Path,
    preferred_name: &str,
    preferred_version: &str,
    repo_name: &str,
) -> PackageInfo {
    use crate::backends::cross::foreign_meta::{is_placeholder_name, is_placeholder_version};

    let version = if !is_placeholder_version(preferred_version) {
        crate::backends::cross::foreign_meta::normalize_pkgver(preferred_version)
    } else {
        meta.version.clone()
    };
    let name = if !is_placeholder_name(preferred_name) {
        preferred_name.trim().to_string()
    } else {
        package_name.to_string()
    };
    let url = meta
        .source_url
        .clone()
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| local_path.to_string_lossy().into_owned());

    PackageInfo {
        name,
        version,
        filename: local_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        sha256: meta.sha256.clone(),
        url,
        repo_name: repo_name.to_string(),
        dependencies: meta.dependencies.clone(),
        install_dir: None,
        launcher_path: None,
        desktop_entry_path: None,
    }
}



/// Arch Linux backend implementation
///
/// This backend handles installation of DEB, RPM, and ZST packages on Arch Linux.
pub struct ArchBackend;

/// Stub backend for Debian/Ubuntu (not supported yet)
pub struct DebianStub;

/// Stub backend for Fedora/RHEL (not supported yet)
pub struct FedoraStub;

/// Stub backend for openSUSE (not supported yet)
pub struct OpenSUSEStub;

impl CrossDistroBackend for ArchBackend {
    fn distro_label(&self) -> &'static str {
        "Arch Linux"
    }

    fn supports_current_distro(&self) -> bool {
        true
    }

    fn install_native(
        &self,
        _config: &Config,
        package_path: &Path,
        prompt_behavior: PromptBehavior,
    ) -> Result<()> {
        tracing::info!("Installing native Arch package: {:?}", package_path);
        let name = package_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("package")
            .split('-')
            .next()
            .unwrap_or("package");
        pacman_install_local(package_path, name, "", prompt_behavior)
    }

    fn install_cross_repo(
        &self,
        config: &Config,
        repo: &RepoConfig,
        package_url: &str,
        package_name: &str,
        package_version: &str,
        prompt_behavior: PromptBehavior,
    ) -> Result<()> {
        tracing::info!(
            "Installing {} from repository on Arch (cross-format)",
            package_name
        );

        let build_dir = config.build_root.join(format!("ii-cross-{}", package_name));
        std::fs::create_dir_all(&build_dir)?;

        let filename = package_url
            .split('/')
            .next_back()
            .unwrap_or("package")
            .to_string();

        let package_info = PackageInfo {
            name: package_name.to_string(),
            version: package_version.to_string(),
            filename: filename.clone(),
            sha256: None,
            url: package_url.to_string(),
            repo_name: repo.name.clone(),
            dependencies: Vec::new(),
            install_dir: None,
            launcher_path: None,
            desktop_entry_path: None,
        };

        // Download the package file to the build directory
        let local_pkg_path = build_dir.join(&filename);
        if !local_pkg_path.exists() {
            let mut downloader = crate::infra::download::Downloader::new();
            use crate::core::errors::IiError;
            tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current()
                    .block_on(async { downloader.download(package_url, &local_pkg_path).await })
            })
            .map_err(|e| IiError::PackageOperationFailed(format!("Download failed: {}", e)))?;
        }

        // Generate a proper PKGBUILD using PkgBuildGenerator
        let out = Output::new();
        crate::cli::render::non_native::phase(
            &out,
            crate::cli::render::non_native::OpPhase::Converting,
            Some("foreign package to Arch"),
        );
        let pkgbuild_content =
            crate::app::cross::generate_pkgbuild_for_cross(&package_info, &build_dir)?;
        std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

        let built_pkg = makepkg_build_or_reuse(
            &build_dir,
            package_name,
            package_version,
            prompt_behavior,
            &out,
        )?;

        out.info(format!("Package ready: {}", built_pkg.display()));
        pacman_install_local(
            &built_pkg,
            package_name,
            package_version,
            prompt_behavior,
        )
    }

    fn install_cross_deb(
        &self,
        config: &Config,
        package_path: &Path,
        preferred_name: &str,
        preferred_version: &str,
        prompt_behavior: PromptBehavior,
        package_meta: Option<&PackageInfo>,
    ) -> Result<()> {
        use crate::backends::cross::foreign_meta::{ForeignFormat, ForeignPackageMeta};

        tracing::info!("Installing DEB package on Arch (cross-format)");

        let preferred = package_meta.cloned().unwrap_or_else(|| {
            seed_package_info(preferred_name, preferred_version, package_path, "local-deb")
        });
        let meta =
            ForeignPackageMeta::resolve(package_path, Some(&preferred), ForeignFormat::Deb);
        let package_name = resolve_package_name(preferred_name, || Ok(meta.name.clone()))?;

        let build_dir = config
            .build_root
            .join(format!("ii-cross-deb-{}", package_name));
        std::fs::create_dir_all(&build_dir)?;

        let filename = package_path.file_name().unwrap_or("package.deb".as_ref());
        let local_deb_path = build_dir.join(filename);
        std::fs::copy(package_path, &local_deb_path)?;

        let package_info = package_info_from_meta(
            &package_name,
            &meta,
            &local_deb_path,
            preferred_name,
            preferred_version,
            preferred.repo_name.as_str(),
        );

        tracing::info!(
            "Resolved cross DEB package as '{}' version '{}' ({} deps)",
            package_info.name,
            package_info.version,
            package_info.dependencies.len()
        );

        let out = Output::new();
        crate::cli::render::non_native::phase(
            &out,
            crate::cli::render::non_native::OpPhase::Converting,
            Some("DEB to Arch package"),
        );

        let pkgbuild_content = crate::builder::pkgbuild::PkgBuildGenerator::generate_deb_pkgbuild(
            &package_name,
            &package_info,
            &local_deb_path,
        )?;
        std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

        let built_pkg = makepkg_build_or_reuse(
            &build_dir,
            &package_name,
            &package_info.version,
            prompt_behavior,
            &out,
        )?;

        out.info(format!("Package ready: {}", built_pkg.display()));
        pacman_install_local(
            &built_pkg,
            &package_name,
            &package_info.version,
            prompt_behavior,
        )
    }

    fn install_cross_rpm(
        &self,
        config: &Config,
        package_path: &Path,
        preferred_name: &str,
        preferred_version: &str,
        prompt_behavior: PromptBehavior,
        package_meta: Option<&PackageInfo>,
    ) -> Result<()> {
        use crate::backends::cross::foreign_meta::{ForeignFormat, ForeignPackageMeta};

        tracing::info!("Installing RPM package on Arch (cross-format)");

        let preferred = package_meta.cloned().unwrap_or_else(|| {
            seed_package_info(preferred_name, preferred_version, package_path, "local-rpm")
        });
        let meta =
            ForeignPackageMeta::resolve(package_path, Some(&preferred), ForeignFormat::Rpm);
        let package_name = resolve_package_name(preferred_name, || Ok(meta.name.clone()))?;

        let build_dir = config
            .build_root
            .join(format!("ii-cross-rpm-{}", package_name));
        std::fs::create_dir_all(&build_dir)?;

        let filename = package_path.file_name().unwrap_or("package.rpm".as_ref());
        let local_rpm_path = build_dir.join(filename);
        std::fs::copy(package_path, &local_rpm_path)?;

        let package_info = package_info_from_meta(
            &package_name,
            &meta,
            &local_rpm_path,
            preferred_name,
            preferred_version,
            preferred.repo_name.as_str(),
        );

        tracing::info!(
            "Resolved cross RPM package as '{}' version '{}' ({} deps)",
            package_info.name,
            package_info.version,
            package_info.dependencies.len()
        );

        let out = Output::new();
        crate::cli::render::non_native::phase(
            &out,
            crate::cli::render::non_native::OpPhase::Converting,
            Some("RPM to Arch package"),
        );

        let pkgbuild_content = crate::builder::pkgbuild::PkgBuildGenerator::generate_rpm_pkgbuild(
            &package_name,
            &package_info,
            &local_rpm_path,
        )?;
        std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

        let built_pkg = makepkg_build_or_reuse(
            &build_dir,
            &package_name,
            &package_info.version,
            prompt_behavior,
            &out,
        )?;

        out.info(format!("Package ready: {}", built_pkg.display()));
        pacman_install_local(
            &built_pkg,
            &package_name,
            &package_info.version,
            prompt_behavior,
        )
    }

    fn install_cross_zst(
        &self,
        _config: &Config,
        package_path: &Path,
        prompt_behavior: PromptBehavior,
    ) -> Result<()> {
        tracing::info!("Installing ZST package on Arch (native format)");
        let name = package_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("package")
            .split('-')
            .next()
            .unwrap_or("package");
        pacman_install_local(package_path, name, "", prompt_behavior)
    }
}

/// Stub implementation for Debian/Ubuntu
///
/// ⚠️  TODO: Implement Debian/Ubuntu backend
///
/// This stub allows the code to compile and detection to work, but cross-format
/// installation is not yet implemented for Debian-based distributions.
///
/// WHEN IMPLEMENTING:
/// 1. Rename `DebianStub` → `DebianBackend`
/// 2. Change `supports_current_distro()` to return `true`
/// 3. Implement the following methods:
///    - install_native(): Install .deb files with apt/dkg
///    - install_cross_deb(): Natively install DEB (no conversion needed)
///    - install_cross_rpm(): Convert RPM → DEB using alien (or similar)
///    - install_cross_zst(): Extract Arch package, manual install to /opt
///    - install_cross_repo(): Handle repository-based installations
/// 4. Update test_backend_detection() in distro.rs to mark Debian as fully supported
/// 5. Test on actual Debian/Ubuntu systems
///
/// REFERENCE: See `ArchBackend` above for a full implementation example.
///
/// Debian/Ubuntu packages to consider:
/// - alien: Converts between package formats (rpm→deb, etc.)
/// - dpkg: Low-level package manager
/// - apt: High-level package manager
impl CrossDistroBackend for DebianStub {
    fn distro_label(&self) -> &'static str {
        "Debian/Ubuntu"
    }

    fn supports_current_distro(&self) -> bool {
        // TODO: Change to `true` when implementing Debian backend
        false
    }

    fn install_native(
        &self,
        _config: &Config,
        _package_path: &Path,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native DEB packages with apt/dpkg."
                .to_string(),
        ))
    }

    fn install_cross_repo(
        &self,
        _config: &Config,
        _repo: &RepoConfig,
        _package_url: &str,
        _package_name: &str,
        _package_version: &str,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native DEB packages with apt/dpkg."
                .to_string(),
        ))
    }

    fn install_cross_deb(
        &self,
        _config: &Config,
        _package_path: &Path,
        _package_name: &str,
        _package_version: &str,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
        _package_meta: Option<&crate::core::models::package_info::PackageInfo>,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             DEB packages should be installed directly with apt/dpkg."
                .to_string(),
        ))
    }

    fn install_cross_rpm(
        &self,
        _config: &Config,
        _package_path: &Path,
        _package_name: &str,
        _package_version: &str,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
        _package_meta: Option<&crate::core::models::package_info::PackageInfo>,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }

    fn install_cross_zst(
        &self,
        _config: &Config,
        _package_path: &Path,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Debian/Ubuntu is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }
}

/// Stub implementation for Fedora/RHEL
///
/// ⚠️  TODO: Implement Fedora/RHEL backend
///
/// This stub allows the code to compile and detection to work, but cross-format
/// installation is not yet implemented for Red Hat-based distributions.
///
/// WHEN IMPLEMENTING:
/// 1. Rename `FedoraStub` → `FedoraBackend`
/// 2. Change `supports_current_distro()` to return `true`
/// 3. Implement the following methods:
///    - install_native(): Install .rpm files with dnf/yum
///    - install_cross_rpm(): Natively install RPM (no conversion needed)
///    - install_cross_deb(): Convert DEB → RPM using alien (or similar)
///    - install_cross_zst(): Extract Arch package, manual install to /opt
///    - install_cross_repo(): Handle repository-based installations
/// 4. Update test_backend_detection() in distro.rs to mark Fedora as fully supported
/// 5. Test on actual Fedora/RHEL/CentOS/Alma/Rocky systems
///
/// REFERENCE: See `ArchBackend` above for a full implementation example.
///
/// Fedora/RHEL packages to consider:
/// - alien: Converts between package formats (deb→rpm, etc.)
/// - rpm: Low-level package manager
/// - dnf/yum: High-level package manager
impl CrossDistroBackend for FedoraStub {
    fn distro_label(&self) -> &'static str {
        "Fedora/RHEL"
    }

    fn supports_current_distro(&self) -> bool {
        // TODO: Change to `true` when implementing Fedora backend
        false
    }

    fn install_native(
        &self,
        _config: &Config,
        _package_path: &Path,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native RPM packages with dnf/yum."
                .to_string(),
        ))
    }

    fn install_cross_repo(
        &self,
        _config: &Config,
        _repo: &RepoConfig,
        _package_url: &str,
        _package_name: &str,
        _package_version: &str,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native RPM packages with dnf/yum."
                .to_string(),
        ))
    }

    fn install_cross_deb(
        &self,
        _config: &Config,
        _package_path: &Path,
        _package_name: &str,
        _package_version: &str,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
        _package_meta: Option<&crate::core::models::package_info::PackageInfo>,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }

    fn install_cross_rpm(
        &self,
        _config: &Config,
        _package_path: &Path,
        _package_name: &str,
        _package_version: &str,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
        _package_meta: Option<&crate::core::models::package_info::PackageInfo>,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             RPM packages should be installed directly with dnf/yum."
                .to_string(),
        ))
    }

    fn install_cross_zst(
        &self,
        _config: &Config,
        _package_path: &Path,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on Fedora/RHEL is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }
}

/// Stub implementation for openSUSE
///
/// ⚠️  TODO: Implement openSUSE backend
///
/// This stub allows the code to compile and detection to work, but cross-format
/// installation is not yet implemented for openSUSE.
///
/// WHEN IMPLEMENTING:
/// 1. Rename `OpenSUSEStub` → `OpenSUSEBackend`
/// 2. Change `supports_current_distro()` to return `true`
/// 3. Implement the following methods:
///    - install_native(): Install .rpm files with zypper
///    - install_cross_rpm(): Natively install RPM (no conversion needed)
///    - install_cross_deb(): Convert DEB → RPM using alien (or similar)
///    - install_cross_zst(): Extract Arch package, manual install to /opt
///    - install_cross_repo(): Handle repository-based installations
/// 4. Update test_backend_detection() in distro.rs to mark openSUSE as fully supported
/// 5. Test on actual openSUSE systems (Tumbleweed/Leap)
///
/// REFERENCE: See `ArchBackend` above for a full implementation example.
///
/// openSUSE packages to consider:
/// - alien: Converts between package formats (deb→rpm, etc.)
/// - rpm: Low-level package manager
/// - zypper: High-level package manager
impl CrossDistroBackend for OpenSUSEStub {
    fn distro_label(&self) -> &'static str {
        "openSUSE"
    }

    fn supports_current_distro(&self) -> bool {
        // TODO: Change to `true` when implementing openSUSE backend
        false
    }

    fn install_native(
        &self,
        _config: &Config,
        _package_path: &Path,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             This feature is planned for future releases. \
             For now, please use native RPM packages with zypper."
                .to_string(),
        ))
    }

    fn install_cross_repo(
        &self,
        _config: &Config,
        _repo: &RepoConfig,
        _package_url: &str,
        _package_name: &str,
        _package_version: &str,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }

    fn install_cross_deb(
        &self,
        _config: &Config,
        _package_path: &Path,
        _package_name: &str,
        _package_version: &str,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
        _package_meta: Option<&crate::core::models::package_info::PackageInfo>,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }

    fn install_cross_rpm(
        &self,
        _config: &Config,
        _package_path: &Path,
        _package_name: &str,
        _package_version: &str,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
        _package_meta: Option<&crate::core::models::package_info::PackageInfo>,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             RPM packages should be installed directly with zypper."
                .to_string(),
        ))
    }

    fn install_cross_zst(
        &self,
        _config: &Config,
        _package_path: &Path,
        _prompt_behavior: crate::cli::prompts::PromptBehavior,
    ) -> Result<()> {
        Err(IiError::UnsupportedOperation(
            "Cross-format installation on openSUSE is not supported yet. \
             This feature is planned for future releases."
                .to_string(),
        ))
    }
}

/// Extract package name from a DEB file
fn extract_package_name_from_deb(deb_path: &Path) -> Result<String> {
    let temp_dir = tempfile::Builder::new()
        .prefix("ii-deb-extract-")
        .tempdir()
        .map_err(IiError::IoError)?;

    // List contents to find control archive
    let output = Command::new("ar")
        .arg("t")
        .arg(deb_path)
        .output()
        .map_err(|e| IiError::CommandFailed(format!("ar command failed: {}", e)))?;

    if !output.status.success() {
        return Err(IiError::CommandFailed(
            "Failed to list .deb contents".to_string(),
        ));
    }

    let contents = String::from_utf8_lossy(&output.stdout);
    let control_file = contents
        .lines()
        .find(|line| line.starts_with("control.tar."))
        .ok_or_else(|| IiError::InvalidDebFile("No control.tar found".to_string()))?;

    // Extract control archive: ar extracts with the original member name
    let ar_output = Command::new("ar")
        .arg("x")
        .arg(deb_path)
        .arg(control_file)
        .current_dir(temp_dir.path())
        .output();

    if let Ok(out) = &ar_output {
        if !out.status.success() {
            return Err(IiError::CommandFailed(
                "Failed to extract control archive from .deb".to_string(),
            ));
        }
    }

    // The extracted file keeps its original name (e.g. control.tar.gz)
    let control_archive = temp_dir.path().join(control_file);

    // Extract control archive to get the ./control metadata file
    let extract_dir = temp_dir.path().join("extract");
    std::fs::create_dir_all(&extract_dir).map_err(IiError::IoError)?;
    let tar_output = Command::new("tar")
        .arg("xf")
        .arg(&control_archive)
        .current_dir(&extract_dir)
        .output();

    if let Ok(out) = &tar_output {
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(IiError::CommandFailed(format!(
                "Failed to extract control archive: {}",
                stderr.trim()
            )));
        }
    }

    // Read control file and parse package name
    let control_path = extract_dir.join("./control");
    let content = std::fs::read_to_string(&control_path).map_err(|e| {
        IiError::InvalidDebFile(format!(
            "Cannot read control file at {}: {}",
            control_path.display(),
            e
        ))
    })?;

    for line in content.lines() {
        if let Some(name) = line.strip_prefix("Package: ") {
            return Ok(name.trim().to_string());
        }
    }

    Err(IiError::InvalidDebFile(
        "No Package field in control file".to_string(),
    ))
}

/// Extract package name from an RPM file
fn extract_package_name_from_rpm(rpm_path: &Path) -> Result<String> {
    let output = Command::new("rpm")
        .arg("-qp")
        .arg("--queryformat")
        .arg("%{NAME}")
        .arg(rpm_path)
        .output()
        .map_err(|e| IiError::CommandFailed(format!(
            "rpm command failed: {}. Install the 'rpm-tools' package (Arch: pacman -S rpm-tools) to convert RPMs.",
            e
        )))?;

    if output.status.success() {
        let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !name.is_empty() {
            return Ok(name);
        }
    }

    // Fallback: derive from filename (mullvad-vpn-2024.5-1.x86_64.rpm → mullvad-vpn)
    if let Some(stem) = rpm_path.file_name().and_then(|n| n.to_str()) {
        let stem = stem.trim_end_matches(".rpm");
        if let Some(name) = stem.split('-').next() {
            if !name.is_empty() {
                tracing::warn!(
                    "rpm query failed; using filename-derived name '{}'",
                    name
                );
                // Prefer longest dash-separated prefix before a version-like token
                let parts: Vec<&str> = stem.split('-').collect();
                let mut name_parts = Vec::new();
                for part in parts {
                    if part.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                        break;
                    }
                    name_parts.push(part);
                }
                if !name_parts.is_empty() {
                    return Ok(name_parts.join("-"));
                }
            }
        }
    }

    Err(IiError::CommandFailed(
        "Failed to extract package name from RPM. Install rpm-tools or pass a well-named .rpm file."
            .to_string(),
    ))
}

/// Extract version from an RPM via `rpm -qp` (optional; falls back to 1.0).
fn extract_version_from_rpm(rpm_path: &Path) -> Option<String> {
    let output = Command::new("rpm")
        .arg("-qp")
        .arg("--queryformat")
        .arg("%{VERSION}")
        .arg(rpm_path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if version.is_empty() {
        None
    } else {
        Some(version)
    }
}

/// Extract version from a DEB control file (optional).
fn extract_version_from_deb(deb_path: &Path) -> Option<String> {
    let output = Command::new("dpkg-deb")
        .args(["-f", deb_path.to_str()?, "Version"])
        .output()
        .ok()
        .or_else(|| {
            Command::new("bsdtar")
                .args(["-xOf", deb_path.to_str()?, "./control.tar.gz"])
                .output()
                .ok()
        });

    if let Some(output) = output {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            // dpkg-deb -f prints version alone; control dump needs parsing
            let version = text.lines().next().unwrap_or("").trim();
            if !version.is_empty() && !version.contains(':') {
                return Some(version.to_string());
            }
            for line in text.lines() {
                if let Some(v) = line.strip_prefix("Version: ") {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_conflicting_package_owners() {
        let detail = r#"
error: failed to commit transaction (conflicting files)
MullvadVPN-rpm: /opt/Mullvad VPN/mullvad-vpn exists in filesystem (owned by mullvadvpn)
MullvadVPN-rpm: /usr/bin/mullvad exists in filesystem (owned by mullvadvpn)
other-pkg: /usr/bin/foo exists in filesystem (owned by foo-app)
"#;
        let owners = parse_conflicting_package_owners(detail);
        assert_eq!(owners, vec!["foo-app".to_string(), "mullvadvpn".to_string()]);
        assert!(is_pacman_file_conflict(detail));
    }

    #[test]
    fn test_parse_owned_by_installed_packages_warning() {
        let detail =
            "warning: Package files are already owned by installed package(s): mullvadvpn";
        let owners = parse_conflicting_package_owners(detail);
        assert_eq!(owners, vec!["mullvadvpn".to_string()]);
        assert!(is_pacman_file_conflict(detail));
    }

    #[test]
    fn test_is_pacman_file_conflict_variants() {
        assert!(is_pacman_file_conflict("conflicting files"));
        assert!(is_pacman_file_conflict("exists in filesystem"));
        assert!(is_pacman_file_conflict("already owned by foo"));
        assert!(is_pacman_file_conflict("failed to commit transaction"));
        assert!(!is_pacman_file_conflict("dependency missing: bar"));
    }

    #[test]
    fn test_resolve_package_name_prefers_request() {
        let name = resolve_package_name("mullvad-vpn", || Ok("MullvadVPN".to_string())).unwrap();
        assert_eq!(name, "mullvad-vpn");
        let name = resolve_package_name("unknown", || Ok("MullvadVPN".to_string())).unwrap();
        assert_eq!(name, "MullvadVPN");
    }

    #[test]
    fn test_arch_backend_label() {
        let backend = ArchBackend;
        assert_eq!(backend.distro_label(), "Arch Linux");
        assert!(backend.supports_current_distro());
    }

    #[test]
    fn test_stub_backends() {
        let debian = DebianStub;
        let fedora = FedoraStub;
        let suse = OpenSUSEStub;

        assert_eq!(debian.distro_label(), "Debian/Ubuntu");
        assert_eq!(fedora.distro_label(), "Fedora/RHEL");
        assert_eq!(suse.distro_label(), "openSUSE");

        assert!(!debian.supports_current_distro());
        assert!(!fedora.supports_current_distro());
        assert!(!suse.supports_current_distro());
    }
}

//! Safe extract-managed installation for package formats without a native PM.

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::cli::prompts::PromptBehavior;
use crate::config::{Config, ConfigMode};
use crate::core::errors::{IiError, Result};
use crate::security::Security;
use sha2::Digest;

const MANIFEST_NAME: &str = ".ii-manifest.json";

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct Manifest {
    name: String,
    version: String,
    files: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeFamily {
    Debian,
    Fedora,
    OpenSuse,
}

/// Return the managed installation directory for a validated package identity.
pub fn install_dir(config: &Config, name: &str, version: &str) -> Result<PathBuf> {
    let root = if config.mode == ConfigMode::System {
        PathBuf::from("/opt/ii/apps")
    } else {
        dirs::data_local_dir()
            .ok_or_else(|| IiError::InvalidPath(PathBuf::from("~/.local/share/ii/apps")))?
            .join("ii/apps")
    };
    validate_component(name, "package name")?;
    validate_component(version, "package version")?;
    config.policy.check_path(&root)?;
    Ok(root.join(name).join(version))
}

fn validate_component(value: &str, label: &str) -> Result<()> {
    if value.is_empty()
        || value == "."
        || value == ".."
        || value.contains('/')
        || value.contains('\\')
        || value.contains('\0')
    {
        return Err(IiError::SecurityError {
            reason: format!("invalid {}", label),
            context: value.to_string(),
        });
    }
    Ok(())
}

fn ensure_directory_not_symlink(path: &Path) -> Result<()> {
    if path.exists() {
        let metadata = fs::symlink_metadata(path).map_err(IiError::IoError)?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(IiError::SecurityError {
                reason: "managed installation directory is not a real directory".to_string(),
                context: path.display().to_string(),
            });
        }
    } else {
        fs::create_dir_all(path).map_err(IiError::IoError)?;
    }
    Ok(())
}

fn ensure_real_directory_tree(path: &Path) -> Result<()> {
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component.as_os_str());
        ensure_directory_not_symlink(&current)?;
    }
    Ok(())
}

fn ensure_parent(root: &Path, relative: &Path) -> Result<()> {
    let Some(parent) = relative.parent() else {
        return Ok(());
    };
    let mut current = root.to_path_buf();
    for component in parent.components() {
        let Component::Normal(part) = component else {
            return Err(IiError::SecurityError {
                reason: "archive parent contains an unsafe path component".to_string(),
                context: relative.display().to_string(),
            });
        };
        current.push(part);
        if current.exists() {
            let metadata = fs::symlink_metadata(&current).map_err(IiError::IoError)?;
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err(IiError::SecurityError {
                    reason: "archive path traverses a symlink or non-directory".to_string(),
                    context: relative.display().to_string(),
                });
            }
        } else {
            fs::create_dir(&current).map_err(IiError::IoError)?;
        }
    }
    Ok(())
}

fn safe_relative_path(path: &Path) -> Result<PathBuf> {
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(IiError::SecurityError {
                    reason: "archive path is absolute or escapes the install root".to_string(),
                    context: path.display().to_string(),
                });
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(IiError::SecurityError {
            reason: "archive entry has an empty path".to_string(),
            context: path.display().to_string(),
        });
    }
    Ok(clean)
}

fn safe_symlink_target(parent: &Path, target: &Path) -> Result<()> {
    if target.is_absolute() {
        return Err(IiError::SecurityError {
            reason: "absolute symlink target is not allowed".to_string(),
            context: target.display().to_string(),
        });
    }
    let mut parts = parent.components().collect::<Vec<_>>();
    for component in target.components() {
        match component {
            Component::Normal(part) => parts.push(Component::Normal(part)),
            Component::CurDir => {}
            Component::ParentDir => {
                if parts.pop().is_none() {
                    return Err(IiError::SecurityError {
                        reason: "symlink target escapes the install root".to_string(),
                        context: target.display().to_string(),
                    });
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(IiError::SecurityError {
                    reason: "symlink target escapes the install root".to_string(),
                    context: target.display().to_string(),
                });
            }
        }
    }
    Ok(())
}

fn reject_mode(mode: u32, path: &Path) -> Result<()> {
    if mode & 0o6000 != 0 {
        return Err(IiError::SecurityError {
            reason: "setuid and setgid archive entries are not allowed".to_string(),
            context: path.display().to_string(),
        });
    }
    Ok(())
}

fn write_regular(root: &Path, relative: &Path, data: &[u8], mode: u32) -> Result<()> {
    ensure_parent(root, relative)?;
    let destination = root.join(relative);
    if destination.symlink_metadata().is_ok() {
        return Err(IiError::SecurityError {
            reason: "archive contains duplicate or pre-existing paths".to_string(),
            context: relative.display().to_string(),
        });
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&destination)
        .map_err(IiError::IoError)?;
    file.write_all(data).map_err(IiError::IoError)?;
    #[cfg(unix)]
    fs::set_permissions(
        &destination,
        std::os::unix::fs::PermissionsExt::from_mode(mode & 0o777),
    )
    .map_err(IiError::IoError)?;
    Ok(())
}

fn write_directory(root: &Path, relative: &Path, mode: u32) -> Result<()> {
    ensure_parent(root, relative)?;
    let destination = root.join(relative);
    if destination.exists() {
        let metadata = fs::symlink_metadata(&destination).map_err(IiError::IoError)?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(IiError::SecurityError {
                reason: "archive directory conflicts with another entry".to_string(),
                context: relative.display().to_string(),
            });
        }
    } else {
        fs::create_dir(&destination).map_err(IiError::IoError)?;
    }
    #[cfg(unix)]
    fs::set_permissions(
        &destination,
        std::os::unix::fs::PermissionsExt::from_mode(mode & 0o777),
    )
    .map_err(IiError::IoError)?;
    Ok(())
}

fn write_symlink(root: &Path, relative: &Path, target: &Path) -> Result<()> {
    let parent = relative.parent().unwrap_or_else(|| Path::new(""));
    safe_symlink_target(parent, target)?;
    ensure_parent(root, relative)?;
    let destination = root.join(relative);
    if destination.symlink_metadata().is_ok() {
        return Err(IiError::SecurityError {
            reason: "archive contains duplicate paths".to_string(),
            context: relative.display().to_string(),
        });
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, destination).map_err(IiError::IoError)?;
    #[cfg(not(unix))]
    let _ = (root, relative, target);
    Ok(())
}

fn extract_tar<R: Read>(reader: R, root: &Path, files: &mut BTreeSet<String>) -> Result<()> {
    let mut archive = tar::Archive::new(reader);
    for entry in archive.entries().map_err(IiError::IoError)? {
        let mut entry = entry.map_err(IiError::IoError)?;
        let relative = safe_relative_path(&entry.path().map_err(IiError::IoError)?)?;
        let mode = entry.header().mode().map_err(IiError::IoError)?;
        reject_mode(mode, &relative)?;
        let entry_type = entry.header().entry_type();
        if entry_type.is_hard_link() {
            return Err(IiError::SecurityError {
                reason: "hardlink archive entries are not allowed".to_string(),
                context: relative.display().to_string(),
            });
        }
        if entry_type.is_dir() {
            write_directory(root, &relative, mode)?;
        } else if entry_type.is_symlink() {
            let target = entry
                .link_name()
                .map_err(IiError::IoError)?
                .ok_or_else(|| IiError::SecurityError {
                    reason: "symlink has no target".to_string(),
                    context: relative.display().to_string(),
                })?;
            write_symlink(root, &relative, &target)?;
        } else if entry_type.is_file() {
            let mut data = Vec::new();
            entry.read_to_end(&mut data).map_err(IiError::IoError)?;
            write_regular(root, &relative, &data, mode)?;
        } else {
            return Err(IiError::SecurityError {
                reason: "device, fifo, or unsupported archive entry is not allowed".to_string(),
                context: relative.display().to_string(),
            });
        }
        files.insert(relative.to_string_lossy().into_owned());
    }
    Ok(())
}

fn extract_data_archive(path: &Path, root: &Path, files: &mut BTreeSet<String>) -> Result<()> {
    let file = File::open(path).map_err(IiError::IoError)?;
    let name = path.to_string_lossy();
    if name.ends_with(".gz") {
        extract_tar(flate2::read::GzDecoder::new(file), root, files)
    } else if name.ends_with(".xz") {
        extract_tar(xz2::read::XzDecoder::new(file), root, files)
    } else if name.ends_with(".bz2") {
        extract_tar(bzip2::read::BzDecoder::new(file), root, files)
    } else if name.ends_with(".zst") {
        extract_tar(
            zstd::stream::read::Decoder::new(file)
                .map_err(|e| IiError::PackageOperationFailed(e.to_string()))?,
            root,
            files,
        )
    } else {
        extract_tar(file, root, files)
    }
}

fn required_tool(tool: &str, purpose: &str) -> Result<()> {
    which::which(tool).map_err(|_| {
        IiError::PackageManagerNotFound(format!(
            "Required tool '{}' is missing. Install it to {} and retry.",
            tool, purpose
        ))
    })?;
    Ok(())
}

fn run_command(
    program: &str,
    args: &[&str],
    use_sudo: bool,
    action: &str,
) -> Result<std::process::Output> {
    let mut command = if use_sudo {
        required_tool("sudo", "run system package operations")?;
        let mut command = Command::new("sudo");
        command.arg(program);
        command
    } else {
        Command::new(program)
    };
    let output = command
        .args(args)
        .output()
        .map_err(|e| IiError::CommandFailed(format!("{} could not start: {}", action, e)))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(IiError::CommandFailed(format!(
            "{} failed{}",
            action,
            if detail.is_empty() {
                String::new()
            } else {
                format!(": {}", detail)
            }
        )));
    }
    Ok(output)
}

fn native_install(
    family: NativeFamily,
    config: &Config,
    package_path: &Path,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    if config.dry_run() {
        tracing::info!("Dry run: install native package {}", package_path.display());
        return Ok(());
    }
    let (program, action, tools) = match family {
        NativeFamily::Debian => ("apt", "install local DEB with apt", &["apt", "dpkg"][..]),
        NativeFamily::Fedora => ("dnf", "install local RPM with dnf", &["dnf", "rpm"][..]),
        NativeFamily::OpenSuse => (
            "zypper",
            "install local RPM with zypper",
            &["zypper", "rpm"][..],
        ),
    };
    for tool in tools {
        required_tool(tool, "install native packages")?;
    }
    let auto_yes = prompt_behavior.pm_auto_yes()?;
    let path = package_path
        .to_str()
        .ok_or_else(|| IiError::InvalidPath(package_path.to_path_buf()))?;
    let mut args = vec!["install"];
    if auto_yes {
        args.push(if matches!(family, NativeFamily::OpenSuse) {
            "--non-interactive"
        } else {
            "-y"
        });
    }
    args.push(path);
    run_command(program, &args, !Security::is_root(), action)?;
    Ok(())
}

fn extract_deb(package_path: &Path, root: &Path, files: &mut BTreeSet<String>) -> Result<()> {
    required_tool("ar", "extract DEB data without running maintainer scripts")?;
    let listing = run_command(
        "ar",
        &[
            "t",
            package_path
                .to_str()
                .ok_or_else(|| IiError::InvalidPath(package_path.to_path_buf()))?,
        ],
        false,
        "list DEB members",
    )?;
    let listing_text = String::from_utf8_lossy(&listing.stdout);
    let member = listing_text
        .lines()
        .find(|line| line.trim_start().starts_with("data.tar"))
        .map(str::trim)
        .map(str::to_string)
        .ok_or_else(|| IiError::InvalidDebFile("DEB has no data archive".to_string()))?;
    let temp = tempfile::tempdir().map_err(IiError::IoError)?;
    // `ar x` must run in the temporary directory so only the data member is read.
    let data_path = temp.path().join(&member);
    let mut command = Command::new("ar");
    command.current_dir(temp.path()).args([
        "x",
        package_path
            .to_str()
            .ok_or_else(|| IiError::InvalidPath(package_path.to_path_buf()))?,
        &member,
    ]);
    let output = command
        .output()
        .map_err(|e| IiError::CommandFailed(e.to_string()))?;
    if !output.status.success() {
        return Err(IiError::CommandFailed(format!(
            "extract DEB data archive failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    extract_data_archive(&data_path, root, files)
}

fn parse_hex(bytes: &[u8]) -> Result<usize> {
    usize::from_str_radix(
        std::str::from_utf8(bytes)
            .map_err(|_| IiError::InvalidRpmFile("invalid cpio header".to_string()))?,
        16,
    )
    .map_err(|_| IiError::InvalidRpmFile("invalid cpio numeric field".to_string()))
}

fn extract_cpio(data: &[u8], root: &Path, files: &mut BTreeSet<String>) -> Result<()> {
    let mut offset = 0usize;
    let mut saw_trailer = false;
    loop {
        let Some(header_end) = offset.checked_add(110) else {
            return Err(IiError::InvalidRpmFile(
                "RPM cpio header offset overflow".to_string(),
            ));
        };
        if header_end > data.len() {
            break;
        }
        let header = &data[offset..header_end];
        let magic = &header[..6];
        if magic != b"070701" && magic != b"070702" {
            return Err(IiError::InvalidRpmFile(
                "RPM payload is not newc cpio".to_string(),
            ));
        }
        let mode = parse_hex(&header[14..22])? as u32;
        let nlink = parse_hex(&header[38..46])?;
        let size = parse_hex(&header[54..62])?;
        let name_size = parse_hex(&header[94..102])?;
        offset = header_end;
        if name_size == 0 {
            return Err(IiError::InvalidRpmFile(
                "RPM cpio entry has an empty pathname".to_string(),
            ));
        }
        let Some(name_end) = offset.checked_add(name_size) else {
            return Err(IiError::InvalidRpmFile(
                "RPM cpio pathname offset overflow".to_string(),
            ));
        };
        if name_end > data.len() {
            return Err(IiError::InvalidRpmFile(
                "truncated RPM cpio pathname".to_string(),
            ));
        }
        let name = &data[offset..name_end - 1];
        offset = name_end
            .checked_add(3)
            .map(|padded| padded & !3)
            .ok_or_else(|| {
                IiError::InvalidRpmFile("RPM cpio pathname padding overflow".to_string())
            })?;
        if name == b"TRAILER!!!" {
            saw_trailer = true;
            break;
        }
        let relative =
            safe_relative_path(Path::new(std::str::from_utf8(name).map_err(|_| {
                IiError::InvalidRpmFile("RPM path is not UTF-8".to_string())
            })?))?;
        reject_mode(mode, &relative)?;
        if nlink > 1 {
            return Err(IiError::SecurityError {
                reason: "hardlinked RPM payload entries are not allowed".to_string(),
                context: relative.display().to_string(),
            });
        }
        let Some(data_end) = offset.checked_add(size) else {
            return Err(IiError::InvalidRpmFile(
                "RPM cpio data offset overflow".to_string(),
            ));
        };
        if data_end > data.len() {
            return Err(IiError::InvalidRpmFile(
                "truncated RPM cpio data".to_string(),
            ));
        }
        let payload = &data[offset..data_end];
        let kind = mode & 0o170000;
        match kind {
            0o040000 => write_directory(root, &relative, mode)?,
            0o100000 => write_regular(root, &relative, payload, mode)?,
            0o120000 => write_symlink(
                root,
                &relative,
                Path::new(std::str::from_utf8(payload).map_err(|_| {
                    IiError::InvalidRpmFile("RPM symlink is not UTF-8".to_string())
                })?),
            )?,
            _ => {
                return Err(IiError::SecurityError {
                    reason: "RPM payload contains an unsupported special file".to_string(),
                    context: relative.display().to_string(),
                })
            }
        }
        files.insert(relative.to_string_lossy().into_owned());
        offset = data_end
            .checked_add(3)
            .map(|padded| padded & !3)
            .ok_or_else(|| IiError::InvalidRpmFile("RPM cpio data padding overflow".to_string()))?;
    }
    if !saw_trailer {
        return Err(IiError::InvalidRpmFile(
            "RPM payload is truncated: missing cpio TRAILER!!! entry".to_string(),
        ));
    }
    Ok(())
}

fn extract_rpm(package_path: &Path, root: &Path, files: &mut BTreeSet<String>) -> Result<()> {
    required_tool(
        "rpm2cpio",
        "extract RPM contents without running maintainer scripts",
    )?;
    let output = run_command(
        "rpm2cpio",
        &[package_path
            .to_str()
            .ok_or_else(|| IiError::InvalidPath(package_path.to_path_buf()))?],
        false,
        "extract RPM payload",
    )?;
    extract_cpio(&output.stdout, root, files)
}

/// Extract a foreign DEB, RPM, or Arch ZST into an ii-managed version directory.
pub fn install_foreign(
    format: &str,
    config: &Config,
    package_path: &Path,
    name: &str,
    version: &str,
    prompt_behavior: PromptBehavior,
) -> Result<PathBuf> {
    let destination = install_dir(config, name, version)?;
    let parent = destination
        .parent()
        .ok_or_else(|| IiError::InvalidPath(destination.clone()))?;
    ensure_real_directory_tree(parent)?;
    let temp_parent = tempfile::tempdir_in(parent).map_err(IiError::IoError)?;
    let temp = tempfile::tempdir_in(temp_parent.path()).map_err(IiError::IoError)?;
    let mut files = BTreeSet::new();
    match format {
        "deb" => extract_deb(package_path, temp.path(), &mut files)?,
        "rpm" => extract_rpm(package_path, temp.path(), &mut files)?,
        "zst" => {
            let file = File::open(package_path).map_err(IiError::IoError)?;
            let decoder = zstd::stream::read::Decoder::new(file)
                .map_err(|e| IiError::PackageOperationFailed(format!("read ZST package: {}", e)))?;
            extract_tar(decoder, temp.path(), &mut files)?;
        }
        other => {
            return Err(IiError::UnsupportedOperation(format!(
                "unsupported extract-managed format: {}",
                other
            )))
        }
    }
    let manifest = Manifest {
        name: name.to_string(),
        version: version.to_string(),
        files: files.into_iter().collect(),
    };
    let manifest_path = temp.path().join(MANIFEST_NAME);
    let bytes = serde_json::to_vec_pretty(&manifest)?;
    fs::write(&manifest_path, bytes).map_err(IiError::IoError)?;

    if destination.exists() {
        let proceed = if prompt_behavior.assumes_yes() {
            true
        } else {
            crate::cli::prompts::Prompt::new(format!(
                "Replace managed installation '{}' {}?",
                name, version
            ))
            .default_yes()
            .ask_behavior(prompt_behavior)?
        };
        if !proceed {
            return Err(IiError::AbortedByUser);
        }
        let backup = destination.with_extension("ii-backup");
        if backup.exists() {
            fs::remove_dir_all(&backup).map_err(IiError::IoError)?;
        }
        fs::rename(&destination, &backup).map_err(IiError::IoError)?;
        if let Err(error) = fs::rename(temp.path(), &destination) {
            let _ = fs::rename(&backup, &destination);
            return Err(IiError::IoError(error));
        }
        fs::remove_dir_all(backup).map_err(IiError::IoError)?;
    } else {
        fs::rename(temp.path(), &destination).map_err(IiError::IoError)?;
    }
    Ok(destination)
}

/// Remove an extract-managed install after validating its manifest and paths.
pub fn remove_managed(path: &Path) -> Result<()> {
    let manifest_path = path.join(MANIFEST_NAME);
    let raw = fs::read(&manifest_path).map_err(|_| {
        IiError::PackageOperationFailed(format!(
            "managed package manifest is missing at {}; refusing untracked removal",
            manifest_path.display()
        ))
    })?;
    let manifest: Manifest = serde_json::from_slice(&raw).map_err(|e| {
        IiError::PackageOperationFailed(format!("invalid managed package manifest: {}", e))
    })?;
    let mut paths = manifest.files;
    paths.sort_by_key(|p| std::cmp::Reverse(p.matches('/').count()));
    for relative in &paths {
        let relative = safe_relative_path(Path::new(relative))?;
        let target = path.join(relative);
        if target.symlink_metadata().is_ok() {
            let metadata = fs::symlink_metadata(&target).map_err(IiError::IoError)?;
            if metadata.is_dir() && !metadata.file_type().is_symlink() {
                fs::remove_dir_all(&target).map_err(IiError::IoError)?;
            } else {
                fs::remove_file(&target).map_err(IiError::IoError)?;
            }
        }
    }
    if manifest_path.exists() || manifest_path.symlink_metadata().is_ok() {
        fs::remove_file(&manifest_path).map_err(IiError::IoError)?;
    }
    // Prune implicit parent directories that extraction created but the
    // manifest does not record (for example `usr/bin` created for the entry
    // `usr/bin/foo`). Only empty real directories are removed; recorded
    // entries were handled above and unknown content is left untouched.
    for relative in paths {
        let Some(parent) = Path::new(&relative).parent() else {
            continue;
        };
        let mut current = parent.to_path_buf();
        while !current.as_os_str().is_empty() {
            let target = path.join(&current);
            if let Ok(metadata) = fs::symlink_metadata(&target) {
                if metadata.is_dir() && !metadata.file_type().is_symlink() {
                    // remove_dir succeeds only for empty directories.
                    let _ = fs::remove_dir(&target);
                }
            }
            if !current.pop() {
                break;
            }
        }
    }
    if path.exists() {
        fs::remove_dir(path).map_err(IiError::IoError)?;
    }
    // The version directory's parent (the package name directory) is also
    // created implicitly during install (ensure_real_directory_tree) and is
    // not recorded in the manifest. Remove it only when it is a real, empty
    // directory; other versions or untracked content keep it in place.
    if let Some(parent) = path.parent() {
        if let Ok(metadata) = fs::symlink_metadata(parent) {
            if metadata.is_dir() && !metadata.file_type().is_symlink() {
                let _ = fs::remove_dir(parent);
            }
        }
    }
    Ok(())
}

pub fn install_native_debian(
    config: &Config,
    package_path: &Path,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    native_install(NativeFamily::Debian, config, package_path, prompt_behavior)
}

pub fn install_native_fedora(
    config: &Config,
    package_path: &Path,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    native_install(NativeFamily::Fedora, config, package_path, prompt_behavior)
}

pub fn install_native_opensuse(
    config: &Config,
    package_path: &Path,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    native_install(
        NativeFamily::OpenSuse,
        config,
        package_path,
        prompt_behavior,
    )
}

/// Cache filename for a repository artifact download.
///
/// The name is derived from the URL so two URLs that share a basename never
/// reuse the same cached file, while the original basename stays visible for
/// debugging and suffix-based tooling.
pub fn repo_cache_filename(url: &str, filename: &str) -> String {
    let digest = crate::infra::encoding::hex_encode(sha2::Sha256::digest(url.as_bytes()));
    format!("{}.{}", filename, &digest[..16])
}

/// Download a repository artifact into the shared cache, verifying the
/// checksum when one is known.
///
/// The cache key is URL-derived (see [`repo_cache_filename`]), so a cached
/// file is only ever reused for the exact same URL. When `expected_sha256` is
/// provided, cached files that fail verification are discarded and re-downloaded.
pub fn download_repo_artifact(
    config: &Config,
    url: &str,
    filename: &str,
    expected_sha256: Option<&str>,
) -> Result<PathBuf> {
    let cache_name = repo_cache_filename(url, filename);
    let path = config
        .build_root
        .join("ii-cross-downloads")
        .join(cache_name);
    fs::create_dir_all(path.parent().unwrap_or(&config.build_root)).map_err(IiError::IoError)?;

    let downloader = crate::infra::download::Downloader::new();
    if path.exists() {
        match expected_sha256 {
            Some(expected) if downloader.verify_sha256(&path, expected).is_err() => {
                tracing::warn!(
                    "Cached artifact {} failed checksum; re-downloading",
                    path.display()
                );
                fs::remove_file(&path).map_err(IiError::IoError)?;
            }
            _ => return Ok(path),
        }
    }

    let mut downloader = crate::infra::download::Downloader::new();
    let result = if let Ok(handle) = tokio::runtime::Handle::try_current() {
        tokio::task::block_in_place(|| match expected_sha256 {
            Some(expected) => handle.block_on(downloader.download_and_verify(url, &path, expected)),
            None => handle.block_on(downloader.download(url, &path)),
        })
    } else {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| IiError::Unknown(e.to_string()))?
            .block_on(async {
                match expected_sha256 {
                    Some(expected) => downloader.download_and_verify(url, &path, expected).await,
                    None => downloader.download(url, &path).await,
                }
            })
    };
    result.map_err(|e| IiError::PackageOperationFailed(format!("download {}: {}", url, e)))?;
    Ok(path)
}

pub fn manifest_exists(path: &Path) -> bool {
    path.join(MANIFEST_NAME).is_file()
}

#[cfg(test)]
mod tests {
    use super::{
        extract_cpio, remove_managed, repo_cache_filename, safe_relative_path, safe_symlink_target,
        write_regular, Manifest, MANIFEST_NAME,
    };
    use crate::core::errors::IiError;
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    #[test]
    fn rejects_absolute_and_parent_paths() {
        assert!(safe_relative_path(Path::new("/etc/passwd")).is_err());
        assert!(safe_relative_path(Path::new("../../etc/passwd")).is_err());
    }

    #[test]
    fn rejects_symlink_escape() {
        assert!(safe_symlink_target(Path::new("bin"), Path::new("../../outside")).is_err());
        assert!(safe_symlink_target(Path::new("bin"), Path::new("../lib/app")).is_ok());
    }

    /// Build a single newc (070701) cpio entry with the given mode, size,
    /// name, and payload. Names are NUL-terminated and 4-byte aligned.
    fn cpio_entry(mode: u32, size: usize, nlink: u32, name: &[u8], data: &[u8]) -> Vec<u8> {
        let mut header = Vec::with_capacity(110);
        header.extend_from_slice(b"070701");
        for value in [
            0u32,                  // ino
            mode,                  // mode
            0,                     // uid
            0,                     // gid
            nlink,                 // nlink
            0,                     // mtime
            size as u32,           // filesize
            0,                     // devmajor
            0,                     // devminor
            0,                     // rdevmajor
            0,                     // rdevminor
            name.len() as u32 + 1, // namesize (includes NUL)
            0,                     // check
        ] {
            header.extend_from_slice(format!("{:08x}", value).as_bytes());
        }
        assert_eq!(header.len(), 110);
        let mut out = header;
        out.extend_from_slice(name);
        out.push(0);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out.extend_from_slice(data);
        while out.len() % 4 != 0 {
            out.push(0);
        }
        out
    }

    #[test]
    fn cpio_without_trailer_is_rejected() {
        // A payload that simply ends (no TRAILER!!! entry) must be rejected.
        let data = cpio_entry(0o100644, 3, 1, b"hello.txt", b"abc");
        let root = tempfile::tempdir().unwrap();
        let mut files = BTreeSet::new();
        let err = extract_cpio(&data, root.path(), &mut files).unwrap_err();
        assert!(
            matches!(err, IiError::InvalidRpmFile(_)),
            "expected InvalidRpmFile, got {:?}",
            err
        );
    }

    #[test]
    fn cpio_with_trailer_extracts_files() {
        let mut data = Vec::new();
        data.extend_from_slice(&cpio_entry(0o100644, 3, 1, b"hello.txt", b"abc"));
        data.extend_from_slice(&cpio_entry(0, 0, 1, b"TRAILER!!!", b""));
        let root = tempfile::tempdir().unwrap();
        let mut files = BTreeSet::new();
        extract_cpio(&data, root.path(), &mut files).unwrap();
        assert_eq!(
            fs::read_to_string(root.path().join("hello.txt")).unwrap(),
            "abc"
        );
        assert_eq!(files.len(), 1);
    }

    #[test]
    fn cpio_with_truncated_payload_is_rejected() {
        // Header claims 100 bytes of data but only 3 are present.
        let data = cpio_entry(0o100644, 100, 1, b"hello.txt", b"abc");
        let root = tempfile::tempdir().unwrap();
        let mut files = BTreeSet::new();
        let err = extract_cpio(&data, root.path(), &mut files).unwrap_err();
        assert!(matches!(err, IiError::InvalidRpmFile(_)));
        assert!(files.is_empty());
    }

    #[test]
    fn remove_managed_prunes_implicit_parent_directories() {
        let root = tempfile::tempdir().unwrap();
        let version_dir = root.path().join("app").join("1.0");
        // Simulate extraction: only the file is recorded, but the parent
        // directories were created implicitly by write_regular.
        fs::create_dir_all(version_dir.join("usr/bin")).unwrap();
        fs::write(version_dir.join("usr/bin/app"), "binary").unwrap();
        let manifest = Manifest {
            name: "app".to_string(),
            version: "1.0".to_string(),
            files: vec!["usr/bin/app".to_string()],
        };
        fs::write(
            version_dir.join(MANIFEST_NAME),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();

        remove_managed(&version_dir).unwrap();

        assert!(!version_dir.exists(), "version directory must be removed");
        assert!(
            !root.path().join("app").exists(),
            "implicit parent directories must be pruned"
        );
    }

    #[test]
    fn remove_managed_keeps_untracked_content_and_reports() {
        let root = tempfile::tempdir().unwrap();
        let version_dir = root.path().join("app").join("1.0");
        fs::create_dir_all(version_dir.join("usr/bin")).unwrap();
        fs::write(version_dir.join("usr/bin/app"), "binary").unwrap();
        // Untracked file: removal must not delete it silently.
        fs::write(version_dir.join("usr/untracked"), "keep").unwrap();
        let manifest = Manifest {
            name: "app".to_string(),
            version: "1.0".to_string(),
            files: vec!["usr/bin/app".to_string()],
        };
        fs::write(
            version_dir.join(MANIFEST_NAME),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();

        let err = remove_managed(&version_dir).unwrap_err();
        assert!(matches!(err, IiError::IoError(_)));
        assert_eq!(
            fs::read_to_string(version_dir.join("usr/untracked")).unwrap(),
            "keep"
        );
    }

    #[test]
    fn write_regular_creates_implicit_parent_directories() {
        let root = tempfile::tempdir().unwrap();
        write_regular(root.path(), Path::new("usr/bin/app"), b"binary", 0o100755).unwrap();
        assert!(root.path().join("usr/bin/app").exists());
    }

    #[test]
    fn repo_cache_filename_is_url_derived() {
        // Two URLs sharing a basename must never map to the same cache file.
        let a = repo_cache_filename("https://a.example.com/pool/app_1.2.deb", "app_1.2.deb");
        let b = repo_cache_filename("https://b.example.com/pool/app_1.2.deb", "app_1.2.deb");
        assert_ne!(
            a, b,
            "cross-URL basename collision must not reuse a cache file"
        );
        // Same URL is stable so the cache is actually reusable.
        let a2 = repo_cache_filename("https://a.example.com/pool/app_1.2.deb", "app_1.2.deb");
        assert_eq!(a, a2);
        // The result stays a single safe path component (basename + digest).
        assert!(!a.contains('/') && !a.contains(".."));
        assert!(a.starts_with("app_1.2.deb."));
    }
}

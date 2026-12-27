//! Language slots use a separate layout from generic tar packages.
use crate::app::tar::{
    installer::{sanitize_archive_path, with_tar_archive},
    TarInstallError,
};
use crate::core::errors::{IiError, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::os::unix::fs::symlink;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Entry {
    Directory,
    File(String),
    Link(String),
}
pub type Inventory = BTreeMap<String, Entry>;

fn invalid(message: impl Into<String>) -> IiError {
    IiError::InvalidOperation(message.into())
}

/// Extract a single-root archive. Links are created last so they cannot redirect writes.
pub fn extract(archive: &Path, destination: &Path) -> Result<()> {
    extract_tar(archive, destination, true)
}

pub fn extract_flat(archive: &Path, destination: &Path) -> Result<()> {
    extract_tar(archive, destination, false)
}

fn extract_tar(archive: &Path, destination: &Path, strip_root: bool) -> Result<()> {
    fs::create_dir(destination)?;
    let result = with_tar_archive(archive, |archive| {
        let mut root: Option<PathBuf> = None;
        let mut seen = HashSet::new();
        let mut links = Vec::new();
        for entry in archive.entries()? {
            let mut entry = entry?;
            let path = sanitize_archive_path(&entry.path()?)?;
            let relative = if strip_root {
                let mut parts = path.components();
                let first = match parts.next() {
                    Some(Component::Normal(p)) => PathBuf::from(p),
                    _ => continue,
                };
                if root.as_ref().is_some_and(|r| r != &first) {
                    return Err(TarInstallError::Install(
                        "archive has multiple roots".into(),
                    ));
                }
                root.get_or_insert(first);
                parts.as_path().to_path_buf()
            } else {
                path
            };
            if relative.as_os_str().is_empty() {
                continue;
            }
            let kind = entry.header().entry_type();
            if !seen.insert(relative.clone()) {
                return Err(TarInstallError::Install("duplicate archive member".into()));
            }
            let target = destination.join(&relative);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            if kind.is_file() || kind.is_dir() {
                entry.unpack(&target)?;
            } else if kind.is_symlink() || kind.is_hard_link() {
                let link = entry
                    .link_name()?
                    .ok_or_else(|| TarInstallError::Install("missing link target".into()))?
                    .into_owned();
                links.push((relative, link, kind.is_hard_link()));
            } else {
                return Err(TarInstallError::Install(
                    "unsupported archive member type".into(),
                ));
            }
        }
        for (relative, link, hard) in links {
            let target = destination.join(&relative);
            if hard {
                let safe = sanitize_archive_path(&link)?;
                let mut components = safe.components();
                if strip_root {
                    let first = components.next().map(|p| p.as_os_str().to_owned());
                    if first.as_deref() != root.as_ref().map(|p| p.as_os_str()) {
                        return Err(TarInstallError::Install("invalid hard link root".into()));
                    }
                }
                let source = destination.join(components.as_path());
                if !source.is_file() || fs::symlink_metadata(&source)?.file_type().is_symlink() {
                    return Err(TarInstallError::Install("invalid hard link target".into()));
                }
                fs::hard_link(source, target)?;
            } else {
                let mut depth = relative.parent().map_or(0, |p| p.components().count());
                for part in link.components() {
                    match part {
                        Component::CurDir => (),
                        Component::Normal(_) => depth += 1,
                        Component::ParentDir if depth > 0 => depth -= 1,
                        _ => return Err(TarInstallError::Install("escaping archive link".into())),
                    }
                }
                symlink(link, target)?;
            }
        }
        Ok(())
    });
    result.map_err(|e| invalid(e.to_string()))?;
    let canonical_root = destination.canonicalize()?;
    for (name, entry) in inventory(destination)? {
        if matches!(entry, Entry::Link(_)) {
            let resolved = destination.join(&name).canonicalize()?;
            if !resolved.starts_with(&canonical_root) {
                return Err(invalid("archive link resolves outside slot"));
            }
        }
    }
    Ok(())
}

pub fn inventory(root: &Path) -> Result<Inventory> {
    fn visit(root: &Path, dir: &Path, out: &mut Inventory) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .map_err(|e| invalid(e.to_string()))?
                .to_str()
                .ok_or_else(|| invalid("non-UTF8 runtime path"))?
                .to_string();
            let meta = fs::symlink_metadata(&path)?;
            let value = if meta.file_type().is_symlink() {
                Entry::Link(fs::read_link(&path)?.to_string_lossy().into_owned())
            } else if meta.is_dir() {
                visit(root, &path, out)?;
                Entry::Directory
            } else if meta.is_file() {
                let mut file = fs::File::open(&path)?;
                let mut hash = Sha256::new();
                let mut buf = [0u8; 65536];
                loop {
                    let n = file.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    hash.update(&buf[..n]);
                }
                Entry::File(format!("{:x}", hash.finalize()))
            } else {
                return Err(invalid("unexpected runtime file type"));
            };
            out.insert(relative, value);
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    visit(root, root, &mut out)?;
    Ok(out)
}

pub fn replace_link(link: &Path, target: &Path) -> Result<()> {
    use std::os::unix::fs::symlink;
    let parent = link.parent().ok_or_else(|| invalid("link has no parent"))?;
    let temp = tempfile::tempdir_in(parent)?;
    let staged = temp.path().join("link");
    symlink(target, &staged)?;
    fs::rename(staged, link)?;
    Ok(())
}

/// Extract a zip with a single top-level directory. Reject links and special files.
pub fn extract_zip(archive: &Path, destination: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let file = fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| invalid(e.to_string()))?;
    fs::create_dir(destination)?;
    let mut root: Option<PathBuf> = None;
    let mut seen = HashSet::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| invalid(e.to_string()))?;
        let path = sanitize_archive_path(Path::new(
            entry.name().map_err(|e| invalid(e.to_string()))?.as_ref(),
        ))
        .map_err(|e| invalid(e.to_string()))?;
        let mut parts = path.components();
        let first = match parts.next() {
            Some(Component::Normal(p)) => PathBuf::from(p),
            _ => continue,
        };
        if root.as_ref().is_some_and(|p| p != &first) {
            return Err(invalid("zip has multiple roots"));
        }
        root.get_or_insert(first);
        let relative = parts.as_path().to_path_buf();
        if relative.as_os_str().is_empty() {
            continue;
        }
        if !seen.insert(relative.clone()) {
            return Err(invalid("duplicate zip member"));
        }
        let mode = entry.unix_mode().unwrap_or(0);
        if mode & 0o170000 == 0o120000 {
            return Err(invalid("zip contains symlink"));
        }
        let target = destination.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(target)?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)?;
            std::io::copy(&mut entry, &mut out)?;
            if mode != 0 {
                fs::set_permissions(target, fs::Permissions::from_mode(mode & 0o777))?;
            }
        }
    }
    Ok(())
}

//! Language slots use a separate layout from generic tar packages.
use crate::core::errors::{IiError, Result};
use crate::infra::safe_extract::{self, ExtractPolicy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::os::unix::fs::symlink;
use std::path::Path;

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
    extract_staged(archive, destination, strip_root)
}

fn extract_staged(archive: &Path, destination: &Path, strip_root: bool) -> Result<()> {
    let parent = destination.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let temp = tempfile::Builder::new()
        .prefix(".ii-language-")
        .tempdir_in(parent)?;
    let root = temp.path().join("archive");
    let progress = crate::infra::progress::BarConfig::language_bytes(None).start("Extracting");
    safe_extract::extract_with_progress(archive, &root, &ExtractPolicy::default(), |bytes| {
        progress.inc(bytes);
    })?;
    drop(progress);
    if destination.exists() || destination.is_symlink() {
        return Err(invalid("language extraction destination already exists"));
    }
    if strip_root {
        let mut entries = fs::read_dir(&root)?;
        let first = entries.next().ok_or_else(|| invalid("empty archive"))??;
        if entries.next().is_some() || !first.file_type()?.is_dir() {
            return Err(invalid("archive must have one root directory"));
        }
        let subtree = first.path();
        let canonical = subtree.canonicalize()?;
        for (name, entry) in inventory(&subtree)? {
            if matches!(entry, Entry::Link(_)) {
                let target = subtree.join(name).canonicalize()?;
                safe_extract::ensure_within(&canonical, &target)?;
            }
        }
        fs::rename(subtree, destination)?;
    } else {
        fs::rename(root, destination)?;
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
    let parent = link.parent().ok_or_else(|| invalid("link has no parent"))?;
    let temp = tempfile::tempdir_in(parent)?;
    let staged = temp.path().join("link");
    symlink(target, &staged)?;
    fs::rename(staged, link)?;
    Ok(())
}

/// Extract a zip with a single top-level directory.
pub fn extract_zip(archive: &Path, destination: &Path) -> Result<()> {
    extract_staged(archive, destination, true)
}

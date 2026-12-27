//! Policy-controlled extraction into a private staging directory.
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Component, Path, PathBuf};

use crate::core::errors::{IiError, Result};

#[derive(Debug, Clone)]
pub struct ExtractPolicy {
    pub max_total_bytes: u64,
    pub max_entries: u64,
    pub max_path_components: usize,
    pub allow_setuid: bool,
    pub allow_symlink_escape: bool,
}

impl Default for ExtractPolicy {
    fn default() -> Self {
        Self {
            max_total_bytes: 8 * 1024 * 1024 * 1024,
            max_entries: 200_000,
            max_path_components: 32,
            allow_setuid: false,
            allow_symlink_escape: false,
        }
    }
}

fn invalid(message: impl Into<String>) -> IiError {
    IiError::IntegrityError(message.into())
}

pub fn sanitize_entry_name(path: &Path, policy: &ExtractPolicy) -> Result<PathBuf> {
    let mut result = PathBuf::new();
    let mut depth = 0;
    for component in path.components() {
        match component {
            Component::CurDir => (),
            Component::Normal(part) => {
                depth += 1;
                if depth > policy.max_path_components {
                    return Err(invalid("archive path exceeds depth quota"));
                }
                result.push(part);
            }
            _ => return Err(invalid(format!("unsafe archive path: {}", path.display()))),
        }
    }
    Ok(result)
}

pub fn ensure_within(dest: &Path, resolved: &Path) -> Result<()> {
    if resolved.starts_with(dest) {
        Ok(())
    } else {
        Err(invalid("archive link escapes extraction root"))
    }
}

// Check the target lexically before creating the link. Links are created only
// after all file writes, and their resolved paths are checked again afterward.
fn validate_symlink_target(name: &Path, target: &Path, policy: &ExtractPolicy) -> Result<()> {
    if policy.allow_symlink_escape {
        return Ok(());
    }
    let mut depth = name.parent().map_or(0, |p| p.components().count());
    for component in target.components() {
        match component {
            Component::CurDir => (),
            Component::Normal(_) => depth += 1,
            Component::ParentDir if depth > 0 => depth -= 1,
            _ => return Err(invalid("archive link escapes extraction root")),
        }
    }
    Ok(())
}

struct Extractor<'a> {
    root: &'a Path,
    policy: &'a ExtractPolicy,
    bytes: u64,
    entries: u64,
    seen: HashSet<PathBuf>,
    files: HashSet<PathBuf>,
    links: Vec<(PathBuf, PathBuf, bool)>,
    progress: &'a mut dyn FnMut(u64),
}

impl<'a> Extractor<'a> {
    fn new(root: &'a Path, policy: &'a ExtractPolicy, progress: &'a mut dyn FnMut(u64)) -> Self {
        Self {
            root,
            policy,
            bytes: 0,
            entries: 0,
            seen: HashSet::new(),
            files: HashSet::new(),
            links: Vec::new(),
            progress,
        }
    }

    fn entry(&mut self, path: &Path) -> Result<PathBuf> {
        self.entries = self
            .entries
            .checked_add(1)
            .ok_or_else(|| invalid("entry quota exceeded"))?;
        if self.entries > self.policy.max_entries {
            return Err(invalid("extraction exceeded quota for entries"));
        }
        let name = sanitize_entry_name(path, self.policy)?;
        if !name.as_os_str().is_empty() && !self.seen.insert(name.clone()) {
            return Err(invalid(format!(
                "duplicate archive entry: {}",
                name.display()
            )));
        }
        Ok(name)
    }

    fn directory(&self, name: &Path) -> Result<()> {
        fs::create_dir_all(self.root.join(name))?;
        Ok(())
    }

    fn file(&mut self, name: &Path, reader: &mut impl Read, mode: u32) -> Result<()> {
        let target = self.root.join(name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)?;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let count = reader.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            self.bytes = self
                .bytes
                .checked_add(count as u64)
                .ok_or_else(|| invalid("byte quota exceeded"))?;
            if self.bytes > self.policy.max_total_bytes {
                return Err(invalid("extraction exceeded quota for uncompressed bytes"));
            }
            output.write_all(&buffer[..count])?;
            (self.progress)(count as u64);
        }
        let mask = if self.policy.allow_setuid {
            0o7777
        } else {
            0o777
        };
        output.set_permissions(fs::Permissions::from_mode(mode & mask))?;
        self.files.insert(name.to_path_buf());
        Ok(())
    }

    fn link(&mut self, name: PathBuf, target: PathBuf, hard: bool) -> Result<()> {
        if hard {
            sanitize_entry_name(&target, self.policy)?;
        } else {
            validate_symlink_target(&name, &target, self.policy)?;
        }
        self.links.push((name, target, hard));
        Ok(())
    }

    fn finish(self) -> Result<()> {
        let root = self.root.canonicalize()?;
        let mut symlinks = Vec::new();
        for (name, _, _) in &self.links {
            if let Some(parent) = self.root.join(name).parent() {
                fs::create_dir_all(parent)?;
            }
        }
        for (name, target, hard) in self.links {
            let path = self.root.join(&name);
            // No archive links may redirect creation of another link.
            if let Some(parent) = path.parent() {
                ensure_within(&root, &parent.canonicalize()?)?;
            }
            if hard {
                let target = sanitize_entry_name(&target, self.policy)?;
                if !self.files.contains(&target) {
                    return Err(invalid("hard link target is not an extracted regular file"));
                }
                fs::hard_link(self.root.join(target), path)?;
            } else {
                symlink(target, &path)?;
                symlinks.push(path);
            }
        }
        if !self.policy.allow_symlink_escape {
            for path in symlinks {
                let resolved = path
                    .canonicalize()
                    .map_err(|_| invalid("unresolved or cyclic archive link"))?;
                ensure_within(&root, &resolved)?;
            }
        }
        Ok(())
    }
}

fn extract_tar(reader: impl Read, state: &mut Extractor<'_>) -> Result<()> {
    let mut archive = tar::Archive::new(reader);
    for entry in archive.entries()? {
        let mut entry = entry?;
        let name = state.entry(&entry.path()?)?;
        let kind = entry.header().entry_type();
        if name.as_os_str().is_empty() {
            if !kind.is_dir() {
                return Err(invalid("empty archive entry name"));
            }
            continue;
        }
        if kind.is_dir() {
            state.directory(&name)?;
        } else if kind.is_file() {
            let mode = entry.header().mode()?;
            state.file(&name, &mut entry, mode)?;
        } else if kind.is_symlink() || kind.is_hard_link() {
            let target = entry
                .link_name()?
                .ok_or_else(|| invalid("missing link target"))?
                .into_owned();
            state.link(name, target, kind.is_hard_link())?;
        } else {
            return Err(invalid("unsupported archive entry type"));
        }
    }
    Ok(())
}

fn read_padding(reader: &mut impl Read, length: u64) -> Result<()> {
    let count = (4 - length % 4) % 4;
    let mut padding = [0; 3];
    reader.read_exact(&mut padding[..count as usize])?;
    Ok(())
}

// RPM payloads use the newc cpio format. Parse entries here so they receive
// the same path, mode, link and byte checks as tar and zip entries.
fn extract_cpio(mut reader: impl Read, state: &mut Extractor<'_>) -> Result<()> {
    let mut inodes: HashMap<(u64, u64, u64), PathBuf> = HashMap::new();
    let mut pending: HashMap<(u64, u64, u64), Vec<PathBuf>> = HashMap::new();
    loop {
        let mut header = [0u8; 110];
        reader.read_exact(&mut header)?;
        if &header[..6] != b"070701" {
            return Err(invalid("unsupported cpio format"));
        }
        let field = |index: usize| -> Result<u64> {
            let start = 6 + index * 8;
            let value = std::str::from_utf8(&header[start..start + 8])
                .map_err(|_| invalid("invalid cpio header"))?;
            u64::from_str_radix(value, 16).map_err(|_| invalid("invalid cpio header"))
        };
        let inode = (field(7)?, field(8)?, field(0)?);
        let mode = field(1)? as u32;
        let nlink = field(4)?;
        let size = field(6)?;
        let name_size = field(11)?;
        if name_size == 0 || name_size > 4096 {
            return Err(invalid("invalid cpio name length"));
        }
        let mut name = vec![0; name_size as usize];
        reader.read_exact(&mut name)?;
        if name.pop() != Some(0) || name.contains(&0) {
            return Err(invalid("invalid cpio name"));
        }
        read_padding(&mut reader, 110 + name_size)?;
        if name == b"TRAILER!!!" {
            if size != 0 {
                return Err(invalid("invalid cpio trailer"));
            }
            break;
        }
        let name = state.entry(Path::new(&std::ffi::OsString::from_vec(name)))?;
        if name.as_os_str().is_empty() {
            if mode & 0o170000 != 0o040000 || size != 0 {
                return Err(invalid("invalid cpio entry"));
            }
            continue;
        }
        match mode & 0o170000 {
            0o040000 if size == 0 => state.directory(&name)?,
            0o100000 => {
                if nlink > 1 && size == 0 {
                    pending.entry(inode).or_default().push(name);
                } else {
                    if nlink > 1 && inodes.contains_key(&inode) {
                        return Err(invalid("duplicate cpio hard link data"));
                    }
                    let mut data = (&mut reader).take(size);
                    state.file(&name, &mut data, mode)?;
                    if data.limit() != 0 {
                        return Err(invalid("truncated cpio entry"));
                    }
                    if nlink > 1 {
                        inodes.insert(inode, name.clone());
                        for link in pending.remove(&inode).unwrap_or_default() {
                            state.link(link, name.clone(), true)?;
                        }
                    }
                }
            }
            0o120000 if size <= 4096 => {
                let mut target = vec![0; size as usize];
                reader.read_exact(&mut target)?;
                state.bytes = state
                    .bytes
                    .checked_add(size)
                    .ok_or_else(|| invalid("byte quota exceeded"))?;
                if state.bytes > state.policy.max_total_bytes {
                    return Err(invalid("extraction exceeded quota for uncompressed bytes"));
                }
                state.link(
                    name,
                    PathBuf::from(std::ffi::OsString::from_vec(target)),
                    false,
                )?;
            }
            _ => return Err(invalid("unsupported cpio entry type")),
        }
        read_padding(&mut reader, size)?;
    }
    for (inode, mut names) in pending {
        let source = if let Some(source) = inodes.get(&inode) {
            source.clone()
        } else {
            let source = names
                .pop()
                .ok_or_else(|| invalid("empty cpio link group"))?;
            state.file(&source, &mut &b""[..], 0o644)?;
            source
        };
        for name in names {
            state.link(name, source.clone(), true)?;
        }
    }
    Ok(())
}

fn extract_zip(file: fs::File, state: &mut Extractor<'_>) -> Result<()> {
    let mut archive = zip::ZipArchive::new(file).map_err(|e| invalid(e.to_string()))?;
    if archive.len() as u64 > state.policy.max_entries {
        return Err(invalid("extraction exceeded quota for entries"));
    }
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| invalid(e.to_string()))?;
        let name = state.entry(Path::new(
            entry.name().map_err(|e| invalid(e.to_string()))?.as_ref(),
        ))?;
        let mode = entry
            .unix_mode()
            .unwrap_or(if entry.is_dir() { 0o755 } else { 0o644 });
        let kind = mode & 0o170000;
        if name.as_os_str().is_empty() {
            return Err(invalid("empty archive entry name"));
        }
        if kind == 0o120000 {
            let mut target = Vec::new();
            entry.by_ref().take(4097).read_to_end(&mut target)?;
            if target.len() > 4096 {
                return Err(invalid("archive link target too long"));
            }
            state.bytes = state
                .bytes
                .checked_add(target.len() as u64)
                .ok_or_else(|| invalid("byte quota exceeded"))?;
            if state.bytes > state.policy.max_total_bytes {
                return Err(invalid("extraction exceeded quota for uncompressed bytes"));
            }
            let target =
                String::from_utf8(target).map_err(|_| invalid("invalid archive link target"))?;
            state.link(name, PathBuf::from(target), false)?;
        } else if entry.is_dir() && (kind == 0 || kind == 0o040000) {
            state.directory(&name)?;
        } else if kind == 0 || kind == 0o100000 {
            state.file(&name, &mut entry, mode)?;
        } else {
            return Err(invalid("unsupported archive entry type"));
        }
    }
    Ok(())
}

/// Extract an archive atomically. The destination must be absent or empty.
pub fn extract(archive_path: &Path, dest: &Path, policy: &ExtractPolicy) -> Result<()> {
    extract_with_progress(archive_path, dest, policy, |_| {})
}

pub fn extract_with_progress(
    archive_path: &Path,
    dest: &Path,
    policy: &ExtractPolicy,
    mut progress: impl FnMut(u64),
) -> Result<()> {
    extract_verified(archive_path, dest, policy, None, &mut progress)
}

/// Recheck a verified archive after extraction and before publishing the tree.
pub fn extract_verified(
    archive_path: &Path,
    dest: &Path,
    policy: &ExtractPolicy,
    expected: Option<&str>,
    mut progress: impl FnMut(u64),
) -> Result<()> {
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    if dest.is_symlink()
        || (dest.exists() && (!dest.is_dir() || fs::read_dir(dest)?.next().is_some()))
    {
        return Err(invalid("extraction destination must be an empty directory"));
    }
    let stage = tempfile::Builder::new()
        .prefix(".ii-extract-")
        .tempdir_in(parent)?;
    let root = stage.path().join("root");
    fs::create_dir(&root)?;
    let mut state = Extractor::new(&root, policy, &mut progress);
    let file = fs::File::open(archive_path)?;
    let name = archive_path.to_string_lossy().to_ascii_lowercase();
    let reader: Box<dyn Read> = if name.ends_with(".zip") {
        extract_zip(file, &mut state)?;
        state.finish()?;
        crate::infra::verification::verify_file(archive_path, expected)?;
        fs::rename(&root, dest)?;
        return Ok(());
    } else if name.ends_with(".cpio") {
        extract_cpio(file, &mut state)?;
        state.finish()?;
        crate::infra::verification::verify_file(archive_path, expected)?;
        fs::rename(&root, dest)?;
        return Ok(());
    } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        Box::new(flate2::read::GzDecoder::new(file))
    } else if name.ends_with(".tar.xz") {
        Box::new(xz2::read::XzDecoder::new(file))
    } else if name.ends_with(".tar.bz2") {
        Box::new(bzip2::read::BzDecoder::new(file))
    } else if name.ends_with(".tar.zst") || name.ends_with(".tar.zstd") {
        Box::new(zstd::Decoder::new(file)?)
    } else if name.ends_with(".tar") {
        Box::new(file)
    } else {
        return Err(IiError::UnsupportedOperation(format!(
            "unsupported archive: {}",
            archive_path.display()
        )));
    };
    // Bound tar headers and extension records as well as file payloads.
    let stream_limit = policy
        .max_total_bytes
        .saturating_add(policy.max_entries.saturating_mul(1024))
        .saturating_add(1024 * 1024);
    let mut limited = reader.take(stream_limit.saturating_add(1));
    let result = extract_tar(&mut limited, &mut state);
    if limited.limit() == 0 {
        return Err(invalid("extraction exceeded quota for tar stream"));
    }
    result?;
    state.finish()?;
    crate::infra::verification::verify_file(archive_path, expected)?;
    fs::rename(&root, dest)?;
    Ok(())
}

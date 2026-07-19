//! Bounded single-directory file matching by suffix.

use std::fs;
use std::path::{Path, PathBuf};

use crate::core::errors::{IiError, Result};

/// Return the first regular file in `dir` whose name ends with one of `suffixes`.
///
/// Suffix list order is priority. Within a matching suffix, paths are ordered
/// lexicographically for determinism.
pub fn first_file_with_suffixes(dir: &Path, suffixes: &[&str]) -> Result<Option<PathBuf>> {
    let mut entries = Vec::new();
    let read_dir = fs::read_dir(dir).map_err(|e| IiError::MakepkgFailed(e.to_string()))?;
    for entry in read_dir {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                tracing::warn!("Error reading directory entry: {}", e);
                continue;
            }
        };
        let path = entry.path();
        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(e) => {
                tracing::warn!("Error checking file type for {}: {}", path.display(), e);
                continue;
            }
        };
        if !file_type.is_file() {
            continue;
        }
        entries.push(path);
    }
    entries.sort();

    for suffix in suffixes {
        for path in &entries {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.ends_with(suffix) {
                    return Ok(Some(path.clone()));
                }
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::first_file_with_suffixes;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn prefers_earlier_suffix_and_skips_nested() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("pkg.pkg.tar.gz"), b"a").unwrap();
        fs::write(dir.path().join("pkg.pkg.tar.zst"), b"b").unwrap();
        fs::create_dir_all(dir.path().join("nested")).unwrap();
        fs::write(dir.path().join("nested/other.pkg.tar.zst"), b"c").unwrap();

        let suffixes = [".pkg.tar.zst", ".pkg.tar.gz"];
        let found = first_file_with_suffixes(dir.path(), &suffixes)
            .unwrap()
            .unwrap();
        assert_eq!(found.file_name().unwrap(), "pkg.pkg.tar.zst");
    }

    #[test]
    fn lexicographic_within_same_suffix() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("b.pkg.tar"), b"b").unwrap();
        fs::write(dir.path().join("a.pkg.tar"), b"a").unwrap();
        let found = first_file_with_suffixes(dir.path(), &[".pkg.tar"])
            .unwrap()
            .unwrap();
        assert_eq!(found.file_name().unwrap(), "a.pkg.tar");
    }
}

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::config::{RepoConfig, RepoType};
use crate::core::dal::models::Repository;
use crate::core::errors::{IiError, Result};
use crate::infra::progress::{SpinnerOptions, SpinnerTheme, SpinnerType};
use indicatif::ProgressBar;

/// Progress bar style template for tar operations.
const PROGRESS_STYLE: &str = "    {spinner:.green} [{bar:40}] {percent}% {msg}";
/// Progress bar characters: filled, edge, empty — edge animates by cycling.
const PROGRESS_CHARS: &str = "█▓▒░";

pub(crate) fn tar_spinner_options() -> SpinnerOptions {
    SpinnerOptions {
        spinner_type: SpinnerType::MovingDots,
        theme: SpinnerTheme::Ocean,
        show_message: true,
        tick_interval: std::time::Duration::from_millis(150),
        min_message_interval: std::time::Duration::from_millis(500),
    }
}

pub(crate) fn tar_launcher_bin_dir(is_root: bool) -> Result<PathBuf> {
    if is_root {
        Ok(PathBuf::from("/usr/local/bin"))
    } else {
        dirs::home_dir()
            .map(|home| home.join(".local/bin"))
            .ok_or_else(|| {
                IiError::IoError(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "Cannot determine home directory for ~/.local/bin",
                ))
            })
    }
}

/// Convert Repository to RepoConfig for tarball repos.
pub(crate) fn repo_to_config(repo: &Repository) -> Result<RepoConfig> {
    if repo.repo_type != "tarball" {
        return Err(IiError::InvalidOperation(format!(
            "Not a tarball repository: {}",
            repo.repo_type
        )));
    }

    let (archive_type, install_path) = if let Some(metadata) = &repo.metadata {
        use serde_json::Value;
        if let Ok(Value::Object(map)) = serde_json::from_str(metadata) {
            let archive_type = map
                .get("archive_type")
                .and_then(|v| v.as_str())
                .unwrap_or("tar.gz")
                .to_string();
            let install_path = map
                .get("install_path")
                .and_then(|v| v.as_str())
                .unwrap_or("/opt")
                .to_string();
            (archive_type, install_path)
        } else {
            ("tar.gz".to_string(), "/opt".to_string())
        }
    } else {
        ("tar.gz".to_string(), "/opt".to_string())
    };

    Ok(RepoConfig {
        name: repo.name.clone(),
        url: repo.url.clone(),
        repo_type: RepoType::Tarball {
            archive_type,
            install_path,
        },
        enabled: repo.enabled,
    })
}

/// Estimate extracted size for progress UI.
///
/// Tries to read tar entry headers for a closer estimate. Falls back to the old
/// compressed-size multiplier heuristic if header scanning is unavailable.
pub(crate) fn estimate_extracted_size(archive_path: &Path, filename: &str) -> u64 {
    if let Some(unpacked) = estimate_unpacked_tar_size(archive_path) {
        return unpacked.max(1);
    }

    let archive_size = std::fs::metadata(archive_path)
        .map(|m| m.len())
        .unwrap_or(1);
    let multiplier = if filename.ends_with(".xz") { 4 } else { 3 };
    archive_size.saturating_mul(multiplier).max(1)
}

/// Extract archive with a live progress bar.
///
/// Spawns extraction in a thread and polls the destination directory size.
pub(crate) fn extract_with_progress(
    archive_path: &Path,
    dest_dir: &Path,
    estimated_size: u64,
) -> Result<()> {
    let mut progress_len = estimated_size.max(1);
    let pb = ProgressBar::new(progress_len);
    pb.set_style(
        indicatif::ProgressStyle::default_bar()
            .template(PROGRESS_STYLE)
            .expect("invalid progress template")
            .progress_chars(PROGRESS_CHARS),
    );
    pb.set_message("Extracting...");
    pb.set_position(0); // Ensure starting at 0

    let archive = archive_path.to_path_buf();
    let dest = dest_dir.to_path_buf();
    let done = Arc::new(AtomicBool::new(false));
    let done_clone = done.clone();
    let dest_clone = dest_dir.to_path_buf();

    let handle = std::thread::spawn(move || {
        let result = crate::app::git::install::extract_archive(&archive, &dest);
        done_clone.store(true, Ordering::Relaxed);
        result
    });

    // Small delay to ensure progress bar renders before extraction starts
    std::thread::sleep(std::time::Duration::from_millis(50));

    while !done.load(Ordering::Relaxed) {
        let current = dir_size(&dest_clone);
        if current > 0 {
            if current > progress_len {
                progress_len = current;
                pb.set_length(progress_len);
            }
            pb.set_position(current.min(progress_len));
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }

    let result = handle
        .join()
        .map_err(|_| IiError::PackageOperationFailed("Extraction thread panicked".to_string()))?;

    let final_size = dir_size(dest_dir);
    if final_size > progress_len {
        progress_len = final_size;
    }

    match result {
        Ok(()) => {
            // Ensure the successful bar always completes at 100%.
            progress_len = final_size.max(1);
            pb.set_length(progress_len);
            pb.set_position(progress_len);
            pb.finish_with_message("Extraction complete.");
            Ok(())
        }
        Err(e) => {
            pb.set_length(progress_len.max(1));
            pb.set_position(final_size.min(progress_len.max(1)));
            pb.finish_with_message("Extraction failed.");
            Err(e)
        }
    }
}

fn dir_size(path: &Path) -> u64 {
    let mut size = 0u64;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_dir() {
                    size += dir_size(&entry.path());
                } else {
                    size += meta.len();
                }
            }
        }
    }
    size
}

fn estimate_unpacked_tar_size(archive_path: &Path) -> Option<u64> {
    let file = std::fs::File::open(archive_path).ok()?;
    let file_name = archive_path.to_string_lossy().to_ascii_lowercase();

    let reader: Box<dyn Read> = if file_name.ends_with(".tar.gz") || file_name.ends_with(".tgz") {
        Box::new(flate2::read::GzDecoder::new(file))
    } else if file_name.ends_with(".tar.xz") {
        Box::new(xz2::read::XzDecoder::new(file))
    } else if file_name.ends_with(".tar.bz2") {
        Box::new(bzip2::read::BzDecoder::new(file))
    } else if file_name.ends_with(".tar.zst") || file_name.ends_with(".tar.zstd") {
        Box::new(zstd::Decoder::new(file).ok()?)
    } else if file_name.ends_with(".tar") {
        Box::new(file)
    } else {
        return None;
    };

    let mut archive = tar::Archive::new(reader);
    let mut total = 0u64;
    let entries = archive.entries().ok()?;
    for entry in entries {
        let entry = entry.ok()?;
        let size = entry.header().size().ok()?;
        total = total.saturating_add(size);
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tempfile::tempdir;

    use super::{extract_with_progress, tar_launcher_bin_dir};

    fn create_test_tar(archive_path: &Path, file_name: &str, contents: &[u8]) {
        let file = std::fs::File::create(archive_path).expect("create archive");
        let mut builder = tar::Builder::new(file);
        let mut header = tar::Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, file_name, contents)
            .expect("append tar entry");
        builder.finish().expect("finish tar archive");
    }

    #[test]
    fn extract_with_progress_extracts_tar_archive() {
        let temp = tempdir().expect("tempdir");
        let archive_path = temp.path().join("pkg.tar");
        create_test_tar(&archive_path, "bin/app", b"hello");

        let dest_dir = temp.path().join("out");
        fs::create_dir_all(&dest_dir).expect("create destination");

        extract_with_progress(&archive_path, &dest_dir, 1).expect("extract succeeds");
        let extracted = fs::read(dest_dir.join("bin/app")).expect("read extracted file");
        assert_eq!(extracted, b"hello");
    }

    #[test]
    fn extract_with_progress_rejects_unsupported_archive() {
        let temp = tempdir().expect("tempdir");
        let archive_path = temp.path().join("pkg.zip");
        fs::write(&archive_path, b"not-a-tar").expect("write unsupported archive");

        let dest_dir = temp.path().join("out");
        fs::create_dir_all(&dest_dir).expect("create destination");

        let result = extract_with_progress(&archive_path, &dest_dir, 1);
        assert!(result.is_err());
    }

    #[test]
    fn tar_launcher_bin_dir_uses_home_local_bin_for_user_installs() {
        let Some(home) = dirs::home_dir() else {
            return;
        };

        let bin_dir = tar_launcher_bin_dir(false).expect("resolve user bin dir");
        assert_eq!(bin_dir, home.join(".local/bin"));
        assert!(!bin_dir.starts_with("~"));
    }
}

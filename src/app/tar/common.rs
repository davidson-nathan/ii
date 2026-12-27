use std::path::{Path, PathBuf};

use crate::config::{RepoConfig, RepoType};
use crate::core::errors::{IiError, Result};
use crate::core::models::Repository;
use crate::infra::progress::{SpinnerOptions, SpinnerTheme, SpinnerType};
use indicatif::ProgressBar;

/// Progress bar style template for tar operations.
const PROGRESS_STYLE: &str = "{spinner:.green} [{bar:40}] {percent}% {msg}";
/// Progress bar characters: filled, edge, empty: edge animates by cycling.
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

    let archive_type = "tar.gz".to_string();
    let install_path = "/opt".to_string();

    Ok(RepoConfig {
        name: repo.name.clone(),
        url: repo.url.clone(),
        repo_type: RepoType::Tarball {
            archive_type,
            install_path,
        },
        enabled: repo.enabled,
        allow_unsigned: repo.allow_unsigned,
    })
}

/// Estimate extracted size for progress UI.
///
/// Uses compressed size as an estimate without decompressing untrusted data.
pub(crate) fn estimate_extracted_size(archive_path: &Path, filename: &str) -> u64 {
    let archive_size = std::fs::metadata(archive_path)
        .map(|m| m.len())
        .unwrap_or(1);
    let multiplier = if filename.ends_with(".xz") { 4 } else { 3 };
    archive_size.saturating_mul(multiplier).max(1)
}

/// Extract archive with a live progress bar.
///
/// Progress is reported as bytes are written to staging.
pub(crate) fn extract_with_progress(
    archive_path: &Path,
    dest_dir: &Path,
    estimated_size: u64,
) -> Result<()> {
    let pb = ProgressBar::new(estimated_size.max(1));
    pb.set_style(
        indicatif::ProgressStyle::default_bar()
            .template(PROGRESS_STYLE)
            .expect("invalid progress template")
            .progress_chars(PROGRESS_CHARS),
    );
    pb.set_message("Extracting...");
    let result = crate::infra::safe_extract::extract_with_progress(
        archive_path,
        dest_dir,
        &crate::infra::safe_extract::ExtractPolicy::default(),
        |bytes| {
            if pb.position().saturating_add(bytes) > pb.length().unwrap_or(0) {
                pb.set_length(pb.position().saturating_add(bytes));
            }
            pb.inc(bytes);
        },
    );
    if result.is_ok() {
        pb.finish_with_message("Extraction complete.");
    } else {
        pb.abandon_with_message("Extraction failed.");
    }
    result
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

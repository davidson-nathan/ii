use std::path::{Path, PathBuf};
use crate::error::{IiError, Result};
use crate::download::Downloader;

use crate::security::Security;

/// Worker for handling unprivileged tasks
pub struct Worker;

impl Worker {
    /// Spawn a worker process to download a file
    /// This should be called by the privileged controller
    pub fn spawn_download(url: &str, target: &Path, sha256: Option<&str>, user: &str, temp_dir: &Path) -> Result<()> {
         // Ensure temp_dir is writable by the unprivileged user
        Security::fix_dir_ownership(temp_dir, user)?;

        // Find current executable
        let exe = std::env::current_exe().map_err(|e| IiError::IoError(e))?;
        let exe_str = exe.to_string_lossy();

        let mut args = vec!["internal-worker", "download", url, target.to_str().unwrap()];
        
        if let Some(s) = sha256 {
            args.push("--sha256");
            args.push(s);
        }

        Security::spawn_as_user(&exe_str, &args, user, None)
    }

    /// Spawn a worker process to extract a file
    /// This should be called by the privileged controller
    pub fn spawn_extract(source: &Path, target: &Path, user: &str, temp_dir: &Path) -> Result<()> {
         // Ensure temp_dir is writable by the unprivileged user
        Security::fix_dir_ownership(temp_dir, user)?;

        // Find current executable
        let exe = std::env::current_exe().map_err(|e| IiError::IoError(e))?;
        let exe_str = exe.to_string_lossy();

        let mut args = vec!["internal-worker", "extract", source.to_str().unwrap(), target.to_str().unwrap()];
        
        Security::spawn_as_user(&exe_str, &args, user, None)
    }

    /// Execute a download task (Called by internal-worker command)
    pub async fn download(url: &str, target: &Path, sha256: Option<String>) -> Result<()> {
        // Security check: Ensure we are NOT running as root?
        // Ideally yes, but for now let's just do the work. The Controller is responsible for dropping privs.
        // But we can log deeply.
        tracing::debug!("Worker: Downloading {} to {}", url, target.display());

        // Ensure target directory exists
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| IiError::IoError(e))?;
        }

        let mut downloader = Downloader::new();
        if let Some(expected) = sha256 {
            downloader.download_and_verify(url, target, &expected).await?;
        } else {
            downloader.download(url, target).await?;
        }

        Ok(())
    }

    /// Execute an extract task
    pub async fn extract(source: &Path, target: &Path) -> Result<()> {
        tracing::debug!("Worker: Extracting {} to {}", source.display(), target.display());

        if !source.exists() {
            return Err(IiError::FileNotFound(source.to_path_buf()));
        }

        if !target.exists() {
            std::fs::create_dir_all(target).map_err(|e| IiError::IoError(e))?;
        }

        // Use native extraction
        // We use blocking task because tar extraction is CPU/IO bound
        let source_owned = source.to_path_buf();
        let target_owned = target.to_path_buf();

        tokio::task::spawn_blocking(move || {
            let file = std::fs::File::open(&source_owned).map_err(|e| IiError::IoError(e))?;
            
            // Determine compression
            let decoder: Box<dyn std::io::Read> = if source_owned.extension().map_or(false, |e| e == "gz" || e == "tgz") {
                Box::new(flate2::read::GzDecoder::new(file))
            } else if source_owned.extension().map_or(false, |e| e == "xz") {
                Box::new(xz2::read::XzDecoder::new(file))
            } else if source_owned.extension().map_or(false, |e| e == "bz2") {
                Box::new(bzip2::read::BzDecoder::new(file))
            } else {
                Box::new(file)
            };

            let mut archive = tar::Archive::new(decoder);
            
            // Prevent Zip Slip / Path Traversal
            archive.set_preserve_permissions(false); // Don't try to restore permissions (we might not own them)
            archive.set_unpack_xattrs(false);
            
            archive.unpack(&target_owned).map_err(|e| IiError::PackageOperationFailed(format!(
                "Worker failed to extract: {}", e
            )))
        }).await.map_err(|e| IiError::Unknown(e.to_string()))??;

        Ok(())
    }
}

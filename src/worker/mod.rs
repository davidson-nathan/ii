use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, OperationDetails};
use crate::core::source::PackageSource;
use crate::infra::download::Downloader;
use std::path::Path;

use crate::security::Security;
use crate::History;

/// Worker for handling unprivileged tasks
///
/// # Security Model
///
/// Worker processes MUST NOT run as root. They verify this on entry:
///
/// - `download()`: Refuses to run if `is_root() == true`
/// - `extract()`: Refuses to run if `is_root() == true`
///
/// This prevents:
/// - Malicious downloads from writing to sensitive locations
/// - Archive extraction bombs from exploiting root permissions
/// - Privilege escalation via worker tasks
///
/// # Spawning
///
/// Workers are spawned by the controller (root) using:
///
/// ```ignore
/// Security::spawn_as_user(binary, args, user, cwd)?
/// ```
///
/// This uses `runuser -u <user>` to drop privileges before spawning.
pub struct Worker;

impl Worker {
    /// Spawn a worker process to download a file
    ///
    /// This should be called by the privileged controller (root).
    /// The worker will verify it is NOT running as root before executing.
    pub fn spawn_download(
        url: &str,
        target: &Path,
        sha256: Option<&str>,
        user: &str,
        temp_dir: &Path,
    ) -> Result<()> {
        // Ensure temp_dir is writable by the unprivileged user
        Security::fix_dir_ownership(temp_dir, user)?;

        // Find current executable
        let exe = std::env::current_exe().map_err(IiError::IoError)?;
        let exe_str = exe.to_string_lossy();

        let target_str = target
            .to_str()
            .ok_or_else(|| IiError::InvalidPath(target.to_path_buf()))?;
        let mut args = vec!["internal-worker", "download", url, target_str];

        if let Some(s) = sha256 {
            args.push("--sha256");
            args.push(s);
        }

        Security::spawn_as_user(&exe_str, &args, user, None)
    }

    /// Spawn a worker process to extract a file
    ///
    /// This should be called by the privileged controller (root).
    /// The worker will verify it is NOT running as root before executing.
    pub fn spawn_extract(source: &Path, target: &Path, user: &str, temp_dir: &Path) -> Result<()> {
        // Ensure temp_dir is writable by the unprivileged user
        Security::fix_dir_ownership(temp_dir, user)?;

        // Find current executable
        let exe = std::env::current_exe().map_err(IiError::IoError)?;
        let exe_str = exe.to_string_lossy();

        let source_str = source
            .to_str()
            .ok_or_else(|| IiError::InvalidPath(source.to_path_buf()))?;
        let target_str = target
            .to_str()
            .ok_or_else(|| IiError::InvalidPath(target.to_path_buf()))?;
        let args = vec!["internal-worker", "extract", source_str, target_str];

        Security::spawn_as_user(&exe_str, &args, user, None)
    }

    /// Execute a download task (Called by internal-worker command)
    ///
    /// # Security
    ///
    /// CRITICAL: This function verifies it is NOT running as root before
    /// executing any download. Downloads running as root could write files
    /// to sensitive system locations, enabling privilege escalation.
    pub async fn download(url: &str, target: &Path, sha256: Option<String>) -> Result<()> {
        // CRITICAL SECURITY: Never run downloads as root
        // Downloads could write to sensitive locations if running with elevated privileges
        Security::verify_not_root()?;

        tracing::debug!(
            "Worker: Downloading {} to {} (verified not root)",
            url,
            target.display()
        );

        // Ensure target directory exists
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(IiError::IoError)?;
        }

        let mut downloader = Downloader::new();
        if let Some(expected) = sha256 {
            downloader
                .download_and_verify(url, target, &expected)
                .await?;
        } else {
            downloader.download(url, target).await?;
        }

        Ok(())
    }

    /// Execute an extract task
    ///
    /// # Security
    ///
    /// CRITICAL: This function verifies it is NOT running as root before
    /// executing any extraction. Malicious archives could exploit root
    /// permissions to place files anywhere on the filesystem (e.g., setuid
    /// binaries, cron jobs, systemd services).
    pub async fn extract(source: &Path, target: &Path) -> Result<()> {
        // CRITICAL SECURITY: Never run archive extraction as root
        // Malicious archives could exploit root permissions to place files anywhere
        Security::verify_not_root()?;

        tracing::debug!(
            "Worker: Extracting {} to {} (verified not root)",
            source.display(),
            target.display()
        );

        if !source.exists() {
            return Err(IiError::FileNotFound(source.to_path_buf()));
        }

        if !target.exists() {
            std::fs::create_dir_all(target).map_err(IiError::IoError)?;
        }

        // Use native extraction
        // We use blocking task because tar extraction is CPU/IO bound
        let source_owned = source.to_path_buf();
        let target_owned = target.to_path_buf();

        tokio::task::spawn_blocking(move || {
            let file = std::fs::File::open(&source_owned).map_err(IiError::IoError)?;

            // Determine compression
            let decoder: Box<dyn std::io::Read> = if source_owned
                .extension()
                .is_some_and(|e| e == "gz" || e == "tgz")
            {
                Box::new(flate2::read::GzDecoder::new(file))
            } else if source_owned.extension().is_some_and(|e| e == "xz") {
                Box::new(xz2::read::XzDecoder::new(file))
            } else if source_owned.extension().is_some_and(|e| e == "bz2") {
                Box::new(bzip2::read::BzDecoder::new(file))
            } else {
                Box::new(file)
            };

            let mut archive = tar::Archive::new(decoder);

            // Prevent Zip Slip / Path Traversal
            archive.set_preserve_permissions(false); // Don't try to restore permissions (we might not own them)
            archive.set_unpack_xattrs(false);

            archive.unpack(&target_owned).map_err(|e| {
                IiError::PackageOperationFailed(format!("Worker failed to extract: {}", e))
            })
        })
        .await
        .map_err(|e| IiError::Unknown(e.to_string()))??;

        Ok(())
    }

    /// Register the currently installed ii binary as a managed git package.
    pub fn register_self(version: &str, binary_path: &Path, repository_url: &str) -> Result<()> {
        if version.trim().is_empty() {
            return Err(IiError::ValidationError(
                "version must not be empty".to_string(),
            ));
        }
        if !binary_path.exists() {
            return Err(IiError::FileNotFound(binary_path.to_path_buf()));
        }
        if !repository_url.starts_with("https://") {
            return Err(IiError::ValidationError(
                "repository URL must use HTTPS".to_string(),
            ));
        }

        let app_state = crate::app::get_app_state()?;
        let history = History::new(&app_state.config.db_path)?;
        history.init()?;

        let install_mode = if binary_path.starts_with("/usr") || binary_path.starts_with("/opt") {
            "system"
        } else {
            "user"
        };
        let install_dir = binary_path
            .parent()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default();

        let target = crate::app::git::parse_git_target(&format!("git:{}", repository_url))?;
        let source_type = match target.platform {
            crate::app::git::GitPlatform::GitHub => "git-github",
            crate::app::git::GitPlatform::GitLab => "git-gitlab",
        };
        let package_source = match target.platform {
            crate::app::git::GitPlatform::GitHub => PackageSource::GitHub,
            crate::app::git::GitPlatform::GitLab => PackageSource::GitLab,
        };
        let repo_name = format!(
            "{}-{}",
            source_type,
            target.project_path.replace('/', "-").to_ascii_lowercase()
        );

        let repo_manager = crate::core::dal::repository::RepositoryManager::new(&history.db);
        if repo_manager.get_repository(&repo_name)?.is_none() {
            repo_manager.add_repository(&repo_name, repository_url, source_type, 100, None)?;
        }

        let existed: i64 = history.db.query_row(
            "SELECT COUNT(*) FROM installed_packages WHERE name = 'ii' AND source = ? AND slot = 'default'",
            [source_type],
            |row: &rusqlite::Row<'_>| row.get(0),
        )?;

        history.db.execute(
            "INSERT INTO installed_packages (
                name, version, repo_name, install_mode, install_date, last_checked, latest_available,
                install_dir, launcher_path, desktop_entry_path, source, slot
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(name, source, slot)
             DO UPDATE SET
                version = excluded.version,
                repo_name = excluded.repo_name,
                install_mode = excluded.install_mode,
                install_dir = excluded.install_dir,
                launcher_path = excluded.launcher_path",
            rusqlite::params![
                "ii",
                version,
                repo_name,
                install_mode,
                chrono::Utc::now().to_rfc3339(),
                chrono::Utc::now().to_rfc3339(),
                Option::<String>::None,
                install_dir,
                binary_path.to_string_lossy().to_string(),
                Option::<String>::None,
                source_type,
                "default"
            ],
        )?;

        let install_path = binary_path
            .parent()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default();
        let binary_path_str = binary_path.to_string_lossy().to_string();
        history.upsert_git_package_metadata(
            "ii",
            source_type,
            repository_url,
            version,
            None,
            &install_path,
            &binary_path_str,
            None,
            None,
            true,
            None,
            None,
            "default",
        )?;

        if existed == 0 {
            history.record_install_cross(
                Action::InstallGit,
                "ii",
                package_source,
                Some("default"),
                Some(version),
                Some(OperationDetails::git(
                    repository_url.to_string(),
                    None,
                    None,
                    None,
                    Some("default".to_string()),
                    Some("ii".to_string()),
                    Some(binary_path.to_string_lossy().to_string()),
                    None,
                    None,
                )),
            )?;
        }

        Ok(())
    }
}

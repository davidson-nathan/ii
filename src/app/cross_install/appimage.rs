//! AppImage installation and lifecycle support.

use crate::app::output::appimage::{AppImageOutput, AppImageSummary};
use crate::app::cross_install::smart_capitalize;
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use crate::core::history::{compare_versions, History, VersionCompare};
use crate::core::IoResultExt;
use crate::infra::download::Downloader;
use std::cmp::Ordering;
use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use url::Url;

const USER_INSTALL_ROOT: &str = "~/.local/share/ii/appimage";
const SYSTEM_INSTALL_ROOT: &str = "/opt/ii/appimage";
const USER_BIN_DIR: &str = "~/.local/bin";
const SYSTEM_BIN_DIR: &str = "/usr/local/bin";
const USER_DESKTOP_DIR: &str = "~/.local/share/applications";
const SYSTEM_DESKTOP_DIR: &str = "/usr/local/share/applications";

#[derive(Debug, Clone, Default)]
pub struct AppImageMetadata {
    pub name: Option<String>,
    pub version: Option<String>,
    pub architecture: Option<String>,
    pub icon: Option<String>,
    pub categories: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AppImageInstallResult {
    pub package_name: String,
    pub version: String,
    pub slot: String,
    pub source_url: Option<String>,
    pub install_path: String,
    pub launcher_path: String,
    pub desktop_entry_path: String,
}

#[derive(Debug, Clone)]
pub struct AppImageUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub download_url: String,
    pub download_size: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct AppInfo {
    display_name: String,
    binary_name: String,
    version: String,
    icon: String,
    categories: String,
}

#[derive(Debug)]
pub struct AppImageHandler {
    config: Config,
    system_mode: bool,
    dry_run: bool,
    output: AppImageOutput,
}

impl AppImageHandler {
    pub fn new(config: &Config, system_mode: bool, dry_run: bool) -> Self {
        Self {
            config: config.clone(),
            system_mode,
            dry_run,
            output: AppImageOutput::new(),
        }
    }

    fn downloads_cache_dir(&self) -> PathBuf {
        crate::core::cache::CacheManager::new(self.config.cache_runtime_config())
            .map(|manager| manager.downloads_path())
            .unwrap_or_else(|_| self.config.cache_dir.clone())
    }

    pub async fn download(&self, source: &str) -> Result<PathBuf> {
        if is_url(source) {
            let downloads_dir = self.downloads_cache_dir();
            fs::create_dir_all(&downloads_dir).to_io_result()?;
            let filename = source_filename(source)?;
            let destination = downloads_dir.join(filename);
            let download_cache =
                crate::core::cache::CacheManager::new(self.config.cache_runtime_config())
                    .ok()
                    .map(|manager| manager.download_cache());

            if let Some(cache) = &download_cache {
                if let Some(cached) = cache.get(source)? {
                    return Ok(cached);
                }
            }

            if !destination.exists() && !self.dry_run {
                let mut downloader =
                    Downloader::new().with_rate_limiter(self.config.rate_limiter.clone());
                downloader.download(source, &destination).await?;

                if let Some(cache) = &download_cache {
                    cache.set(source, &destination, None)?;
                }
            }

            return Ok(destination);
        }

        let path = PathBuf::from(source);
        if !path.exists() {
            return Err(IiError::FileNotFound(path));
        }
        Ok(path)
    }

    pub fn make_executable(&self, path: &Path) -> Result<()> {
        if self.dry_run {
            return Ok(());
        }

        let mut permissions = fs::metadata(path).to_io_result()?.permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).to_io_result()?;
        Ok(())
    }

    pub async fn install(
        &self,
        source: &str,
        package_name: &str,
        slot: Option<&str>,
    ) -> Result<AppImageInstallResult> {
        let slot_name = slot.unwrap_or("default");
        if slot_name != "default" {
            crate::core::source::validate_slot_name(slot_name).map_err(IiError::ValidationError)?;
        }

        let downloaded = self.download(source).await?;
        let file_size = fs::metadata(&downloaded)
            .ok()
            .map(|meta| meta.len())
            .unwrap_or(0);
        let source_name = downloaded
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("package.AppImage")
            .to_string();
        self.output
            .show_download(&source_name, file_size, file_size, None, None);

        let paths = self.paths();
        fs::create_dir_all(&paths.install_root).to_io_result()?;
        fs::create_dir_all(&paths.bin_dir).to_io_result()?;
        fs::create_dir_all(&paths.desktop_dir).to_io_result()?;

        let app_info = self.detect_app_info(package_name, slot_name, downloaded.file_name());
        let install_path = paths
            .install_root
            .join(format!("{}.AppImage", app_info.binary_name));

        if !self.dry_run {
            fs::copy(&downloaded, &install_path).to_io_result()?;
        }
        self.make_executable(&install_path)?;
        self.output.show_install("Making executable...", 100);

        let launcher = self.create_symlink(&install_path, &app_info.binary_name)?;
        self.output.show_install("Creating launcher...", 100);

        let desktop_entry = self.create_desktop_entry(&app_info, &launcher)?;
        self.output.show_install("Creating desktop entry...", 100);

        let summary = AppImageSummary {
            name: package_name.to_string(),
            version: app_info.version.clone(),
            source: "appimage".to_string(),
            installed_path: Some(install_path.to_string_lossy().to_string()),
            binary_path: Some(launcher.to_string_lossy().to_string()),
            desktop_path: Some(desktop_entry.to_string_lossy().to_string()),
        };
        self.output.show_summary(&summary);

        Ok(AppImageInstallResult {
            package_name: package_name.to_string(),
            version: app_info.version,
            slot: slot_name.to_string(),
            source_url: if is_url(source) {
                Some(source.to_string())
            } else {
                None
            },
            install_path: install_path.to_string_lossy().to_string(),
            launcher_path: launcher.to_string_lossy().to_string(),
            desktop_entry_path: desktop_entry.to_string_lossy().to_string(),
        })
    }

    pub fn create_symlink(&self, appimage_path: &Path, binary_name: &str) -> Result<PathBuf> {
        let launcher_path = self.paths().bin_dir.join(binary_name);
        if self.dry_run {
            return Ok(launcher_path);
        }

        if launcher_path.exists() {
            fs::remove_file(&launcher_path).to_io_result()?;
        }

        symlink(appimage_path, &launcher_path).to_io_result()?;
        Ok(launcher_path)
    }

    pub fn create_desktop_entry(
        &self,
        app_info: &AppInfo,
        launcher_path: &Path,
    ) -> Result<PathBuf> {
        let desktop_entry_path = self
            .paths()
            .desktop_dir
            .join(format!("{}-appimage.desktop", app_info.binary_name));

        let content = format!(
            "[Desktop Entry]\nType=Application\nName={}\nExec=\"{}\" %U\nIcon={}\nTerminal=false\nCategories={}\n",
            app_info.display_name,
            launcher_path.to_string_lossy(),
            app_info.icon,
            app_info.categories
        );

        if self.dry_run {
            return Ok(desktop_entry_path);
        }

        fs::write(&desktop_entry_path, content).to_io_result()?;
        let mut permissions = fs::metadata(&desktop_entry_path)
            .to_io_result()?
            .permissions();
        permissions.set_mode(0o644);
        fs::set_permissions(&desktop_entry_path, permissions).to_io_result()?;
        Ok(desktop_entry_path)
    }

    pub fn extract_metadata(&self, appimage_path: &Path) -> Result<Option<AppImageMetadata>> {
        let filename = appimage_path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| IiError::InvalidPath(appimage_path.to_path_buf()))?;

        Ok(parse_metadata_from_filename(filename))
    }

    pub fn detect_app_info(
        &self,
        package_name: &str,
        slot: &str,
        source_filename: Option<&std::ffi::OsStr>,
    ) -> AppInfo {
        let filename = source_filename
            .and_then(|name| name.to_str())
            .unwrap_or("package.AppImage");
        let metadata = parse_metadata_from_filename(filename).unwrap_or_default();
        let binary_name = if slot == "default" {
            safe_component(package_name)
        } else {
            format!("{}-{}", safe_component(package_name), safe_component(slot))
        };

        AppInfo {
            display_name: metadata.name.unwrap_or_else(|| {
                // Apply smart capitalization to package name
                smart_capitalize(package_name)
            }),
            binary_name,
            version: metadata.version.unwrap_or_else(|| "unknown".to_string()),
            icon: metadata
                .icon
                .unwrap_or_else(|| "application-x-executable".to_string()),
            categories: metadata
                .categories
                .unwrap_or_else(|| "Utility;".to_string()),
        }
    }

    pub async fn check_for_update(
        &self,
        current_version: &str,
        source_url: &str,
    ) -> Result<Option<AppImageUpdateInfo>> {
        if !is_url(source_url) {
            return Err(IiError::InvalidOperation(
                "AppImage update checks require an HTTP(S) source URL".to_string(),
            ));
        }

        let client = reqwest::Client::new();
        let response = client.head(source_url).send().await?;
        let mut resolved_url = response.url().to_string();
        let mut content_length = response.content_length();

        if !response.status().is_success()
            || response.status() == reqwest::StatusCode::METHOD_NOT_ALLOWED
        {
            let fallback = client.get(source_url).send().await?;
            if !fallback.status().is_success() {
                return Err(IiError::VersionCheckFailed(format!(
                    "Failed to check AppImage update at {}: HTTP {}",
                    source_url,
                    fallback.status()
                )));
            }
            resolved_url = fallback.url().to_string();
            content_length = fallback.content_length();
        }

        let latest_version = infer_version_from_source(&resolved_url).ok_or_else(|| {
            IiError::VersionCheckFailed(format!(
                "Unable to infer AppImage version from URL '{}'",
                resolved_url
            ))
        })?;

        if Self::compare_versions(current_version, &latest_version) == Ordering::Less {
            self.output.show_update_available(
                &infer_package_name(source_url),
                current_version,
                &latest_version,
                content_length,
            );
            return Ok(Some(AppImageUpdateInfo {
                current_version: current_version.to_string(),
                latest_version,
                download_url: resolved_url,
                download_size: content_length,
            }));
        }

        Ok(None)
    }

    pub fn compare_versions(current: &str, latest: &str) -> Ordering {
        match compare_versions(current, latest) {
            VersionCompare::Greater => Ordering::Less,
            VersionCompare::Equal => Ordering::Equal,
            VersionCompare::Lesser => Ordering::Greater,
        }
    }

    pub async fn update(
        &self,
        source_url: &str,
        current_version: &str,
        installed_path: &Path,
    ) -> Result<Option<AppImageUpdateInfo>> {
        let update = match self.check_for_update(current_version, source_url).await? {
            Some(info) => info,
            None => return Ok(None),
        };

        if self.dry_run {
            return Ok(Some(update));
        }

        let temp_path = self.downloads_cache_dir().join(format!(
            ".tmp-{}.AppImage",
            safe_component(&update.latest_version)
        ));
        let mut downloader = Downloader::new().with_rate_limiter(self.config.rate_limiter.clone());
        downloader
            .download(&update.download_url, &temp_path)
            .await?;
        self.make_executable(&temp_path)?;
        self.output.show_install("Making executable...", 100);

        fs::copy(&temp_path, installed_path).to_io_result()?;
        self.make_executable(installed_path)?;
        self.output.show_install("Replacing old version...", 100);
        let _ = fs::remove_file(&temp_path);

        Ok(Some(update))
    }

    pub fn remove_installed_slot(
        history: &mut History,
        package_name: &str,
        slot: Option<&str>,
    ) -> Result<()> {
        let slot_name = slot.unwrap_or("default");

        let lookup = history.db.query_row(
            "SELECT id, install_dir, launcher_path, desktop_entry_path
             FROM installed_packages
             WHERE name = ? AND slot = ? AND source = 'appimage'
             LIMIT 1",
            rusqlite::params![package_name, slot_name],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            },
        );

        let (row_id, install_path, launcher_path, desktop_entry_path) = match lookup {
            Ok(data) => data,
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                return Err(IiError::PackageNotInstalled(format!(
                    "{}@{}",
                    package_name, slot_name
                )))
            }
            Err(e) => return Err(IiError::DatabaseError(e)),
        };

        if let Some(path) = launcher_path {
            let launcher = PathBuf::from(path);
            if launcher.exists() {
                fs::remove_file(&launcher).to_io_result()?;
            }
        }

        if let Some(path) = desktop_entry_path {
            let desktop = PathBuf::from(path);
            if desktop.exists() {
                fs::remove_file(&desktop).to_io_result()?;
            }
        }

        if let Some(path) = install_path {
            let appimage = PathBuf::from(path);
            if appimage.exists() {
                fs::remove_file(&appimage).to_io_result()?;
            }
        }

        history.record_remove_for_installed(package_name, Some(slot_name))?;
        history
            .db
            .execute(
                "DELETE FROM installed_packages WHERE id = ?",
                rusqlite::params![row_id],
            )
            .map_err(IiError::DatabaseError)?;
        Ok(())
    }

    fn paths(&self) -> AppImagePaths {
        AppImagePaths {
            install_root: if self.system_mode {
                PathBuf::from(SYSTEM_INSTALL_ROOT)
            } else {
                expand_home(USER_INSTALL_ROOT)
            },
            bin_dir: if self.system_mode {
                PathBuf::from(SYSTEM_BIN_DIR)
            } else {
                expand_home(USER_BIN_DIR)
            },
            desktop_dir: if self.system_mode {
                PathBuf::from(SYSTEM_DESKTOP_DIR)
            } else {
                expand_home(USER_DESKTOP_DIR)
            },
        }
    }
}

#[derive(Debug, Clone)]
struct AppImagePaths {
    install_root: PathBuf,
    bin_dir: PathBuf,
    desktop_dir: PathBuf,
}

pub fn infer_package_name(source: &str) -> String {
    source_filename(source)
        .ok()
        .and_then(|filename| parse_metadata_from_filename(&filename))
        .and_then(|metadata| metadata.name)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "appimage".to_string())
}

fn parse_metadata_from_filename(filename: &str) -> Option<AppImageMetadata> {
    let stem = filename
        .strip_suffix(".AppImage")
        .or_else(|| filename.strip_suffix(".appimage"))?;

    let parts: Vec<&str> = stem.split('-').collect();
    if parts.is_empty() {
        return None;
    }

    let arch = parts
        .last()
        .copied()
        .filter(|candidate| is_architecture_token(candidate))
        .map(ToString::to_string);

    let mut end = parts.len();
    if arch.is_some() {
        end -= 1;
    }

    let mut version_idx = None;
    for idx in (0..end).rev() {
        if looks_like_version(parts[idx]) {
            version_idx = Some(idx);
            break;
        }
    }

    let (name, version) = if let Some(idx) = version_idx {
        (
            parts[..idx].join("-"),
            Some(
                parts[idx..end]
                    .join("-")
                    .trim_start_matches('v')
                    .to_string(),
            ),
        )
    } else {
        (stem.to_string(), None)
    };

    if name.is_empty() {
        return None;
    }

    Some(AppImageMetadata {
        name: Some(name),
        version,
        architecture: arch,
        icon: None,
        categories: None,
    })
}

fn source_filename(source: &str) -> Result<String> {
    if is_url(source) {
        let parsed = Url::parse(source).map_err(|e| {
            IiError::ValidationError(format!("Invalid AppImage URL '{}': {}", source, e))
        })?;
        let filename = parsed
            .path_segments()
            .and_then(Iterator::last)
            .filter(|segment| !segment.is_empty())
            .ok_or_else(|| {
                IiError::ValidationError(format!(
                    "Unable to determine filename from URL '{}'",
                    source
                ))
            })?;
        return Ok(filename.to_string());
    }

    Path::new(source)
        .file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.to_string())
        .ok_or_else(|| IiError::ValidationError(format!("Invalid AppImage path '{}'", source)))
}

fn is_url(source: &str) -> bool {
    source.starts_with("http://") || source.starts_with("https://")
}

fn looks_like_version(token: &str) -> bool {
    let trimmed = token.trim_start_matches('v');
    !trimmed.is_empty() && trimmed.chars().next().is_some_and(|c| c.is_ascii_digit())
}

fn is_architecture_token(token: &str) -> bool {
    matches!(
        token.to_ascii_lowercase().as_str(),
        "x86_64"
            | "amd64"
            | "aarch64"
            | "arm64"
            | "armv7l"
            | "i386"
            | "x86"
            | "ppc64le"
            | "riscv64"
    )
}

fn infer_version_from_source(source: &str) -> Option<String> {
    source_filename(source)
        .ok()
        .and_then(|filename| parse_metadata_from_filename(&filename))
        .and_then(|metadata| metadata.version)
}

fn safe_component(input: &str) -> String {
    let output: String = input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();

    let trimmed = output.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "appimage".to_string()
    } else {
        trimmed
    }
}

fn expand_home(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infer_package_name_from_url_works() {
        let package = infer_package_name("https://example.com/firefox-123.0-x86_64.AppImage");
        assert_eq!(package, "firefox");
    }

    #[test]
    fn parse_metadata_extracts_version_and_architecture() {
        let metadata = parse_metadata_from_filename("firefox-123.0-x86_64.AppImage").unwrap();
        assert_eq!(metadata.name.as_deref(), Some("firefox"));
        assert_eq!(metadata.version.as_deref(), Some("123.0"));
        assert_eq!(metadata.architecture.as_deref(), Some("x86_64"));
    }

    #[test]
    fn compare_versions_matches_expected_ordering() {
        assert_eq!(
            AppImageHandler::compare_versions("1.0.0", "1.1.0"),
            Ordering::Less
        );
        assert_eq!(
            AppImageHandler::compare_versions("1.1.0", "1.1.0"),
            Ordering::Equal
        );
        assert_eq!(
            AppImageHandler::compare_versions("2.0.0", "1.1.0"),
            Ordering::Greater
        );
    }

    #[test]
    fn remove_installed_slot_removes_files_and_row() {
        let temp = tempfile::tempdir().unwrap();
        let db_path = temp.path().join("history.db");
        let mut history = crate::core::history::History::new(&db_path).unwrap();
        history.init().unwrap();

        history
            .db
            .execute(
                "CREATE TABLE IF NOT EXISTS installed_packages (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL,
                    version TEXT NOT NULL,
                    repo_name TEXT,
                    install_mode TEXT NOT NULL,
                    install_date TEXT NOT NULL,
                    last_checked TEXT,
                    latest_available TEXT,
                    install_dir TEXT,
                    launcher_path TEXT,
                    desktop_entry_path TEXT,
                    source TEXT NOT NULL DEFAULT 'native',
                    slot TEXT NOT NULL DEFAULT 'default'
                )",
                [],
            )
            .unwrap();

        let installed = temp.path().join("firefox.AppImage");
        let launcher = temp.path().join("firefox");
        let desktop = temp.path().join("firefox.desktop");
        std::fs::write(&installed, "binary").unwrap();
        std::fs::write(&launcher, "launcher").unwrap();
        std::fs::write(&desktop, "[Desktop Entry]").unwrap();

        history
            .db
            .execute(
                "INSERT INTO installed_packages (
                    name, version, repo_name, install_mode, install_date, install_dir,
                    launcher_path, desktop_entry_path, source, slot
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                rusqlite::params![
                    "firefox",
                    "123.0",
                    "appimage",
                    "user",
                    "2026-01-01T00:00:00Z",
                    installed.to_string_lossy(),
                    launcher.to_string_lossy(),
                    desktop.to_string_lossy(),
                    "appimage",
                    "default",
                ],
            )
            .unwrap();

        AppImageHandler::remove_installed_slot(&mut history, "firefox", None).unwrap();

        assert!(!installed.exists());
        assert!(!launcher.exists());
        assert!(!desktop.exists());

        let count: i64 = history
            .db
            .query_row("SELECT COUNT(*) FROM installed_packages", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 0);
    }
}

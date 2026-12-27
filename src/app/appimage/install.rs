//! AppImage installation logic.

use super::types::{AppImageHandler, AppImageInstallResult, AppImageMetadata, AppInfo};
use crate::app::appimage::output::AppImageSummary;
use crate::app::cross::smart_capitalize;
use crate::core::errors::{IiError, Result};
use crate::core::IoResultExt;
use crate::infra::download::Downloader;
use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use url::Url;

impl AppImageHandler {
    pub async fn download(&self, source: &str) -> Result<PathBuf> {
        if is_url(source) {
            // Reject plain HTTP (and other schemes) early; same policy as core Downloader.
            crate::infra::download::validate_download_url(source)?;
            let checksum = self.config.verification.expected(source, None)?;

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
                    crate::infra::verification::verify_file(&cached, checksum.as_deref())?;
                    return Ok(cached);
                }
            }

            if !destination.exists() && !self.dry_run {
                let mut downloader =
                    Downloader::new().with_rate_limiter(self.config.rate_limiter.clone());
                crate::infra::verification::download(
                    &mut downloader,
                    source,
                    &destination,
                    checksum.as_deref(),
                )
                .await?;

                if let Some(cache) = &download_cache {
                    cache.set(source, &destination, None)?;
                }
            }

            if !self.dry_run {
                crate::infra::verification::verify_file(&destination, checksum.as_deref())?;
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
        let provenance = if self.dry_run {
            None
        } else {
            let fingerprint = crate::infra::verification::verify_download(
                &self.config,
                source,
                &downloaded,
                true,
            )
            .await?;
            let checksum = if is_url(source) {
                self.config.verification.expected(source, None)?
            } else {
                None
            };
            Some(crate::infra::verification::Provenance::from_file(
                &downloaded,
                checksum.as_deref(),
                fingerprint,
            )?)
        };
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

        // Backup existing AppImage if present (atomic approach)
        let backup_path = install_path.with_extension("old");
        let had_backup = if install_path.exists() {
            if backup_path.exists() {
                fs::remove_file(&backup_path).to_io_result()?;
            }
            fs::rename(&install_path, &backup_path).to_io_result()?;
            true
        } else {
            false
        };

        // Copy new AppImage
        let copy_result = if !self.dry_run {
            fs::copy(&downloaded, &install_path).to_io_result()
        } else {
            Ok(0)
        };

        // If copy failed, restore backup
        if let Err(ref copy_err) = copy_result {
            if had_backup {
                let _ = fs::remove_file(&install_path);
                let _ = fs::rename(&backup_path, &install_path);
            }
            return Err(IiError::IoError(std::io::Error::other(
                copy_err.to_string(),
            )));
        }

        self.make_executable(&install_path)?;
        self.output.show_install("Making executable...", 100);

        let launcher = self.create_symlink(&install_path, &app_info.binary_name)?;
        self.output.show_install("Creating launcher...", 100);

        // Conditionally create desktop entry based on create_desktop setting
        let desktop_entry = match self.create_desktop {
            Some(true) => {
                // User explicitly requested desktop file creation
                let entry = self.create_desktop_entry(&app_info, &launcher)?;
                self.output.show_install("Creating desktop entry...", 100);
                Some(entry)
            }
            Some(false) => {
                // User explicitly requested no desktop file
                None
            }
            None => {
                // Ask user interactively
                let should_create =
                    crate::app::cross::helpers::prompt_for_desktop_creation(package_name, true)?;
                if should_create {
                    let entry = self.create_desktop_entry(&app_info, &launcher)?;
                    self.output.show_install("Creating desktop entry...", 100);
                    Some(entry)
                } else {
                    None
                }
            }
        };

        // Clean up backup on success
        if had_backup && backup_path.exists() {
            let _ = fs::remove_file(&backup_path);
        }

        let summary = AppImageSummary {
            name: package_name.to_string(),
            version: app_info.version.clone(),
            source: "appimage".to_string(),
            installed_path: Some(install_path.to_string_lossy().to_string()),
            binary_path: Some(launcher.to_string_lossy().to_string()),
            desktop_path: desktop_entry
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
        };
        self.output.show_summary(&summary);

        // Scan install tree (parent dir of the AppImage) for any shipped units
        let out = crate::cli::output::Output::new();
        let scan_dir = install_path.parent().unwrap_or(install_path.as_path());
        crate::app::common::service_detect::notify_if_service_required_from_tree(
            package_name,
            scan_dir,
            crate::cli::prompts::PromptBehavior::default(),
            &out,
        );

        // Record the resolved download URL when it pins the installed
        // version, so update undo can re-fetch this exact artifact. A rolling
        // source link resolves to a URL whose inferred version differs from
        // what was installed, which makes the op non-replayable.
        let asset_url = if is_url(source) {
            match super::update::resolve_final_url(source).await {
                Ok(Some(resolved))
                    if super::update::infer_version_from_source(&resolved).as_deref()
                        == Some(app_info.version.as_str()) =>
                {
                    Some(resolved)
                }
                _ => None,
            }
        } else {
            None
        };

        Ok(AppImageInstallResult {
            package_name: package_name.to_string(),
            provenance,
            version: app_info.version,
            slot: slot_name.to_string(),
            source_url: if is_url(source) {
                Some(source.to_string())
            } else {
                None
            },
            asset_url,
            install_path: install_path.to_string_lossy().to_string(),
            launcher_path: launcher.to_string_lossy().to_string(),
            desktop_entry_path: match desktop_entry {
                Some(path) => path.to_string_lossy().to_string(),
                None => String::new(),
            },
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
}

pub fn parse_metadata_from_filename(filename: &str) -> Option<AppImageMetadata> {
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

pub fn source_filename(source: &str) -> Result<String> {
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

pub fn is_url(source: &str) -> bool {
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

pub fn safe_component(input: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_metadata_extracts_version_and_architecture() {
        let metadata = parse_metadata_from_filename("firefox-123.0-x86_64.AppImage").unwrap();
        assert_eq!(metadata.name.as_deref(), Some("firefox"));
        assert_eq!(metadata.version.as_deref(), Some("123.0"));
        assert_eq!(metadata.architecture.as_deref(), Some("x86_64"));
    }
}

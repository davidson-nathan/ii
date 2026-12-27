//! Types for AppImage installation and lifecycle support.

use crate::app::appimage::output::AppImageOutput;
use crate::config::Config;
use std::path::PathBuf;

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
    /// Resolved download URL when it pins the installed version; None for
    /// rolling source links or local files (non-replayable).
    pub asset_url: Option<String>,
    pub install_path: String,
    pub launcher_path: String,
    pub desktop_entry_path: String,
    pub provenance: Option<crate::infra::verification::Provenance>,
}

#[derive(Debug)]
pub struct AppImageUpdateInfo {
    pub provenance: Option<crate::infra::verification::Provenance>,
    pub current_version: String,
    pub latest_version: String,
    pub download_url: String,
    pub download_size: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct AppInfo {
    pub display_name: String,
    pub binary_name: String,
    pub version: String,
    pub icon: String,
    pub categories: String,
}

#[derive(Debug)]
pub struct AppImageHandler {
    pub config: Config,
    pub system_mode: bool,
    pub dry_run: bool,
    pub output: AppImageOutput,
    /// Desktop file creation preference: None=ask, Some(true)=always, Some(false)=never
    pub create_desktop: Option<bool>,
}

impl AppImageHandler {
    pub fn new(config: &Config, system_mode: bool, dry_run: bool) -> Self {
        Self {
            config: config.clone(),
            system_mode,
            dry_run,
            output: AppImageOutput::new(),
            create_desktop: None, // Ask by default
        }
    }

    pub fn with_create_desktop(mut self, create_desktop: Option<bool>) -> Self {
        self.create_desktop = create_desktop;
        self
    }

    pub fn downloads_cache_dir(&self) -> PathBuf {
        crate::core::cache::CacheManager::new(self.config.cache_runtime_config())
            .map(|manager| manager.downloads_path())
            .unwrap_or_else(|_| self.config.cache_dir.clone())
    }

    pub fn paths(&self) -> AppImagePaths {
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
pub struct AppImagePaths {
    pub install_root: PathBuf,
    pub bin_dir: PathBuf,
    pub desktop_dir: PathBuf,
}

pub fn infer_package_name(source: &str) -> String {
    super::install::source_filename(source)
        .ok()
        .and_then(|filename| super::install::parse_metadata_from_filename(&filename))
        .and_then(|metadata| metadata.name)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "appimage".to_string())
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
}

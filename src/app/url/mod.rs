//! URL-based package installation module
//!
//! This module handles installing packages from direct URLs without automatic updates.
//! Designed for installing specific/older versions in custom slots.

use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::cache::CacheManager;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History};
use crate::core::source::PackageSource;
use crate::infra::progress::Spinner;
use crate::security::Security;
use sha2::Digest;

/// Install format detected from URL/file
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlFormat {
    /// Tar.gz or .tgz
    TarGz,
    /// Tar.xz
    TarXz,
    /// Tar.bz2
    TarBz2,
    /// Zstd compressed tar
    TarZst,
    /// AppImage
    AppImage,
    /// DEB package
    Deb,
    /// RPM package
    Rpm,
    /// Unknown format
    Unknown,
}

impl UrlFormat {
    /// Detect format from URL or file path
    pub fn from_url(url: &str) -> Self {
        if url.ends_with(".tar.gz") || url.ends_with(".tgz") {
            UrlFormat::TarGz
        } else if url.ends_with(".tar.xz") {
            UrlFormat::TarXz
        } else if url.ends_with(".tar.bz2") || url.ends_with(".tbz2") {
            UrlFormat::TarBz2
        } else if url.ends_with(".tar.zst") || url.ends_with(".tzst") {
            UrlFormat::TarZst
        } else if url.ends_with(".AppImage") {
            UrlFormat::AppImage
        } else if url.ends_with(".deb") {
            UrlFormat::Deb
        } else if url.ends_with(".rpm") {
            UrlFormat::Rpm
        } else {
            UrlFormat::Unknown
        }
    }

    /// Detect format from file path (after download)
    pub fn from_path(path: &Path) -> Self {
        let path_str = path.to_string_lossy();
        let format = Self::from_url(&path_str);

        // If format is Unknown, try to detect from file content (magic bytes)
        if format == UrlFormat::Unknown && path.exists() {
            Self::from_magic_bytes(path)
        } else {
            format
        }
    }

    /// Detect format from file magic bytes
    fn from_magic_bytes(path: &Path) -> Self {
        use std::fs::File;
        use std::io::Read;

        let mut file = match File::open(path) {
            Ok(f) => f,
            Err(_) => return UrlFormat::Unknown,
        };

        let mut buffer = [0u8; 16];
        if file.read_exact(&mut buffer).is_err() {
            return UrlFormat::Unknown;
        }

        // gzip: 0x1f 0x8b
        if buffer[0] == 0x1f && buffer[1] == 0x8b {
            return UrlFormat::TarGz;
        }

        // xz: 0xfd 0x37 0x7a 0x58 0x5a 0x00
        if buffer[0] == 0xfd
            && buffer[1] == 0x37
            && buffer[2] == 0x7a
            && buffer[3] == 0x58
            && buffer[4] == 0x5a
            && buffer[5] == 0x00
        {
            return UrlFormat::TarXz;
        }

        // bzip2: 0x42 0x5a 0x68
        if buffer[0] == 0x42 && buffer[1] == 0x5a && buffer[2] == 0x68 {
            return UrlFormat::TarBz2;
        }

        // zstd: 0x28 0xb5 0x2f 0xfd
        if buffer[0] == 0x28 && buffer[1] == 0xb5 && buffer[2] == 0x2f && buffer[3] == 0xfd {
            return UrlFormat::TarZst;
        }

        // ELF executable (AppImage)
        if buffer[0] == 0x7f
            && buffer[1] == 0x45
            && buffer[2] == 0x4c
            && buffer[3] == 0x46
            && buffer.len() > 9
            && buffer[8] == 0x41
            && buffer[9] == 0x49
        {
            return UrlFormat::AppImage;
        }

        UrlFormat::Unknown
    }

    /// Get file extension for this format
    fn extension(&self) -> &'static str {
        match self {
            UrlFormat::TarGz => "tar.gz",
            UrlFormat::TarXz => "tar.xz",
            UrlFormat::TarBz2 => "tar.bz2",
            UrlFormat::TarZst => "tar.zst",
            UrlFormat::AppImage => "AppImage",
            UrlFormat::Deb => "deb",
            UrlFormat::Rpm => "rpm",
            UrlFormat::Unknown => "bin",
        }
    }
}

/// Generic path segments that shouldn't be used as package names
const GENERIC_SEGMENTS: &[&str] = &[
    "stable",
    "latest",
    "download",
    "downloads",
    "releases",
    "archive",
    "archives",
    "bin",
    "binary",
    "dist",
    "packages",
    "package",
    "get",
    "install",
    "file",
];

/// Parse a url: package specification
pub fn parse_url_target(spec: &str) -> Result<(String, String)> {
    // Format: url:https://example.com/package.tar.gz
    let url = spec.trim_start_matches("url:");

    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(IiError::ConfigParseError(format!(
            "Invalid URL: must start with http:// or https://\nGot: {}",
            url
        )));
    }

    let package_name = extract_package_name(url);

    Ok((url.to_string(), package_name))
}

/// Extract a meaningful package name from URL
///
/// Tries to get a good name by:
/// 1. Looking at the last path segment (if it's not generic)
/// 2. Walking backwards to find a non-generic segment
/// 3. Using the domain name as a last resort
fn extract_package_name(url: &str) -> String {
    // Strip query string and fragment
    let path_url = url
        .split('?')
        .next()
        .unwrap_or(url)
        .split('#')
        .next()
        .unwrap_or(url);

    // Parse URL to get path segments
    let path_part = if let Some(after_scheme) = path_url
        .strip_prefix("https://")
        .or_else(|| path_url.strip_prefix("http://"))
    {
        // Skip domain, get path
        after_scheme.find('/').map_or("", |i| &after_scheme[i..])
    } else {
        ""
    };

    let segments: Vec<&str> = path_part.split('/').filter(|s| !s.is_empty()).collect();

    // Try each segment from the end, skipping generic ones and stripping extensions
    let extensions = [
        ".tar.gz",
        ".tgz",
        ".tar.xz",
        ".tar.bz2",
        ".tbz2",
        ".tar.zst",
        ".tzst",
        ".AppImage",
        ".deb",
        ".rpm",
    ];

    for seg in segments.iter().rev() {
        let lower = seg.to_lowercase();
        if GENERIC_SEGMENTS.contains(&lower.as_str()) {
            continue;
        }

        // Strip known extensions
        let mut name = seg.to_string();
        for ext in &extensions {
            if name.ends_with(ext) {
                name = name.trim_end_matches(ext).to_string();
                break;
            }
        }

        if !name.is_empty() {
            return name;
        }
    }

    // Fallback: extract domain name
    let domain = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or("package");

    // Take the first part of the domain (e.g., "github.com" -> "github")
    let domain_name = domain.split('.').next().unwrap_or("package");

    domain_name.to_string()
}

/// Generate a cache filename from the URL
///
/// Uses a hash of the URL to create a unique, deterministic filename.
/// This avoids terrible names like "stable" or "latest" in the cache.
fn cache_filename_for_url(url: &str, format: UrlFormat) -> String {
    let hash = sha2::Sha256::digest(url.as_bytes());
    let hash_str = hex::encode(&hash[..8]);
    format!("url_{}.{}", hash_str, format.extension())
}

/// Get install root directory (consistent with tar/git: ii/apps)
fn get_install_root(system: bool) -> PathBuf {
    if system {
        PathBuf::from("/opt/ii/apps")
    } else {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("~/.local/share"))
            .join("ii/apps")
    }
}

/// Get bin directory for url: packages
fn get_bin_dir(system: bool) -> PathBuf {
    if system {
        PathBuf::from("/usr/local/bin")
    } else {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join(".local/bin")
    }
}

/// Sanitize archive paths to prevent path traversal attacks.
/// (Mirrors the same logic used in git install.)
fn sanitize_archive_path(path: &Path) -> Result<PathBuf> {
    let mut output = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => output.push(part),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(IiError::ValidationError(format!(
                    "Archive contains unsafe path: {}",
                    path.display()
                )));
            }
        }
    }
    Ok(output)
}

/// Install a package from a direct URL
pub async fn install(
    config: &Config,
    history: &mut History,
    package_spec: &str,
    slot: Option<&str>,
    prompt_behavior: PromptBehavior,
    create_desktop: Option<bool>,
    name_override: Option<&str>,
) -> Result<()> {
    let out = Output::new();

    // Show immediate feedback
    let mut spinner =
        Spinner::start_with_options("Preparing installation...", config.spinner_options());

    // ── 1. Parse the package spec ──────────────────────────────────────
    spinner.set_message("Parsing package specification...");
    let (url, extracted_name) = parse_url_target(package_spec)?;
    let package_name = name_override.unwrap_or(&extracted_name).to_string();
    let slot_name = slot.unwrap_or("default").to_string();

    tracing::info!(
        "Installing url package: {} in slot '{}'",
        package_name,
        slot_name
    );

    // ── 2. Set up cache directory ──────────────────────────────────────
    spinner.set_message("Setting up cache directory...");
    let cache = CacheManager::new(config.cache_runtime_config())
        .map_err(|e| IiError::PackageOperationFailed(e.to_string()))?;
    let downloads_dir = cache.downloads_path();
    std::fs::create_dir_all(&downloads_dir)?;

    // ── 3. Determine cache filename and download ──────────────────────
    // Do an initial HEAD request or just try to detect format from URL first.
    // If URL has no extension, we'll detect after download.
    let url_format_guess = UrlFormat::from_url(&url);
    let cache_filename = cache_filename_for_url(&url, url_format_guess);
    let download_path = downloads_dir.join(&cache_filename);

    // Check if we already have a cached download
    // For unknown formats, also check for files with detected extensions
    let url_hash = hex::encode(&sha2::Sha256::digest(url.as_bytes())[..8]);
    let mut download_path = download_path.clone();

    let mut found_cached = false;
    if !download_path.exists() && url_format_guess == UrlFormat::Unknown {
        // Look for any cached file matching our URL hash
        if let Ok(entries) = std::fs::read_dir(&downloads_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("url_") && name.contains(&url_hash) && entry.path().exists() {
                    download_path = entry.path();
                    found_cached = true;
                    break;
                }
            }
        }
    }
    let already_downloaded = download_path.exists() || found_cached;

    if !already_downloaded {
        spinner.clear();

        let mut downloader = crate::infra::download::Downloader::new()
            .with_rate_limiter(config.rate_limiter.clone());

        if Security::is_root() {
            crate::worker::Worker::spawn_download(
                &url,
                &download_path,
                None,
                &config.worker_user,
                &downloads_dir,
            )?;
        } else {
            downloader
                .download_with_progress(&url, &download_path)
                .await?;
        }

        // If format was Unknown, rename with correct extension after download
        if url_format_guess == UrlFormat::Unknown {
            let detected_format = UrlFormat::from_path(&download_path);
            if detected_format != UrlFormat::Unknown {
                let new_name = cache_filename_for_url(&url, detected_format);
                let new_path = downloads_dir.join(&new_name);
                if new_path != download_path {
                    std::fs::rename(&download_path, &new_path).map_err(IiError::IoError)?;
                    download_path = new_path;
                }
            }
        }

        spinner = Spinner::start_with_options("Processing download...", config.spinner_options());
    } else {
        spinner.set_message("Using cached download...");
    }

    // ── 4. Detect actual format ────────────────────────────────────────
    spinner.set_message("Detecting package format...");
    let format = UrlFormat::from_path(&download_path);

    if format == UrlFormat::Unknown {
        return Err(IiError::PackageOperationFailed(
            "Could not detect package format. Supported: .tar.gz, .tar.xz, .tar.bz2, .tar.zst, .AppImage, .deb, .rpm".to_string(),
        ));
    }

    // ── 5. Determine install paths ─────────────────────────────────────
    let is_root = Security::is_root();
    let install_root = get_install_root(is_root);
    let bin_dir = get_bin_dir(is_root);

    std::fs::create_dir_all(&install_root)?;
    std::fs::create_dir_all(&bin_dir)?;

    let install_dir = if slot_name == "default" {
        install_root.join(&package_name)
    } else {
        install_root.join(format!("{}-{}", package_name, slot_name))
    };

    // ── 6. Backup existing installation (if any) ──────────────────────
    let backup_dir = install_dir.with_extension("backup");
    let had_existing = install_dir.exists();

    if had_existing {
        spinner.set_message("Backing up existing installation...");
        if backup_dir.exists() {
            std::fs::remove_dir_all(&backup_dir).map_err(IiError::IoError)?;
        }
        std::fs::rename(&install_dir, &backup_dir).map_err(IiError::IoError)?;
    }

    // ── 7. Extract / Install ──────────────────────────────────────────
    std::fs::create_dir_all(&install_dir)?;

    // Stop the spinner before extraction — tar extraction shows its own progress bar
    // and we don't want both displaying simultaneously.
    spinner.clear();

    let extract_result = match format {
        UrlFormat::TarGz | UrlFormat::TarXz | UrlFormat::TarBz2 | UrlFormat::TarZst => {
            install_tar(&download_path, &install_dir, format)
        }
        UrlFormat::AppImage => install_appimage(&download_path, &install_dir),
        UrlFormat::Deb => {
            crate::backends::cross::install_deb_file(config, &download_path.to_string_lossy())
                .await?;
            // For deb/rpm, the system package manager handles installation
            // Record and return early
            history.record_install_cross(
                Action::Install,
                &package_name,
                PackageSource::Url,
                Some(&slot_name),
                None,
                None,
            )?;

            spinner.success(format!(
                "Installed '{}' in slot '{}'",
                package_name, slot_name
            ));
            out.success(format!(
                "Installed {} in slot '{}'",
                package_name, slot_name
            ));
            return Ok(());
        }
        UrlFormat::Rpm => {
            crate::backends::cross::install_rpm_file(config, &download_path.to_string_lossy())
                .await?;
            history.record_install_cross(
                Action::Install,
                &package_name,
                PackageSource::Url,
                Some(&slot_name),
                None,
                None,
            )?;

            spinner.success(format!(
                "Installed '{}' in slot '{}'",
                package_name, slot_name
            ));
            out.success(format!(
                "Installed {} in slot '{}'",
                package_name, slot_name
            ));
            return Ok(());
        }
        UrlFormat::Unknown => Err(IiError::PackageOperationFailed(
            "Unsupported format".to_string(),
        )),
    };

    // Handle extraction failure — restore backup
    if let Err(e) = extract_result {
        if had_existing {
            let _ = std::fs::remove_dir_all(&install_dir);
            let _ = std::fs::rename(&backup_dir, &install_dir);
        }
        return Err(e);
    }

    // Remove backup on success
    if had_existing && backup_dir.exists() {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }

    // ── 8. Find executable ─────────────────────────────────────────────
    // Start a new spinner now that extraction progress bar has finished.
    spinner = Spinner::start_with_options("Finalizing installation...", config.spinner_options());
    spinner.set_message("Finding executable...");
    let main_binary = crate::app::git::install::find_executable(&install_dir, &package_name, None)
        .ok_or_else(|| {
            IiError::PackageOperationFailed(format!(
                "No executable found in {}",
                install_dir.display()
            ))
        })?;

    tracing::info!("Found executable: {}", main_binary.display());

    // ── 9. Create launcher symlink ─────────────────────────────────────
    let launcher_name = if slot_name == "default" {
        package_name.clone()
    } else {
        format!("{}-{}", package_name, slot_name)
    };
    let launcher_path = bin_dir.join(&launcher_name);

    // Remove existing launcher (file or symlink)
    if launcher_path.exists() || launcher_path.symlink_metadata().is_ok() {
        std::fs::remove_file(&launcher_path).map_err(IiError::IoError)?;
    }
    std::os::unix::fs::symlink(&main_binary, &launcher_path).map_err(IiError::IoError)?;

    // Clear spinner before interactive prompts (sandbox fix, desktop entry)
    spinner.clear();

    // ── 10. Chrome/Electron sandbox fix ────────────────────────────────
    let _ = crate::app::common::sandbox_fix::detect_and_prompt_sandbox_fix(
        &install_dir,
        prompt_behavior,
    );

    // ── 11. Optionally create desktop entry ────────────────────────────
    // Use slot in desktop filename for non-default slots (e.g., vscode@v1.110.0.desktop)
    let desktop_filename = if slot_name == "default" {
        format!("{}.desktop", package_name)
    } else {
        format!("{}@{}.desktop", package_name, slot_name)
    };
    // When a slot is used, show a human-readable label inside the desktop file
    // e.g. "Name=code (v1.110.0)" so the app launcher distinguishes slots.
    let desktop_display_name: Option<String> = if slot_name == "default" {
        None
    } else {
        Some(format!("{} ({})", package_name, slot_name))
    };
    let desktop_entry_path = match create_desktop {
        Some(true) => {
            let desktop_dir = get_desktop_dir(is_root)?;
            std::fs::create_dir_all(&desktop_dir)?;
            let desktop_path = desktop_dir.join(&desktop_filename);
            let _ = crate::app::cross::helpers::write_desktop_entry(
                &package_name,
                &desktop_path,
                &launcher_path,
                desktop_display_name.as_deref(),
            );
            Some(desktop_path)
        }
        Some(false) => None,
        None => {
            let should_create =
                crate::app::cross::helpers::prompt_for_desktop_creation(&package_name, true)?;
            if should_create {
                let desktop_dir = get_desktop_dir(is_root)?;
                std::fs::create_dir_all(&desktop_dir)?;
                let desktop_path = desktop_dir.join(&desktop_filename);
                let _ = crate::app::cross::helpers::write_desktop_entry(
                    &package_name,
                    &desktop_path,
                    &launcher_path,
                    desktop_display_name.as_deref(),
                );
                Some(desktop_path)
            } else {
                None
            }
        }
    };

    // ── 12. Record in history ──────────────────────────────────────────
    spinner = Spinner::start_with_options("Recording installation...", config.spinner_options());
    history.record_install_cross(
        Action::Install,
        &package_name,
        PackageSource::Url,
        Some(&slot_name),
        None,
        None,
    )?;

    // Also record in installed_packages so ii run can find the launcher
    history.record_package(
        "",
        &package_name,
        &slot_name,
        if is_root { "system" } else { "user" },
        Some(&install_dir.to_string_lossy()),
        Some(&launcher_path.to_string_lossy()),
        desktop_entry_path
            .as_ref()
            .map(|p| p.to_string_lossy())
            .as_deref(),
        "url",
        &slot_name,
    )?;

    spinner.success(format!(
        "Installed '{}' in slot '{}'",
        package_name, slot_name
    ));

    out.success(format!(
        "Installed {} in slot '{}' at {}",
        package_name,
        slot_name,
        install_dir.display()
    ));

    Ok(())
}

/// Get the desktop entries directory.
fn get_desktop_dir(is_root: bool) -> Result<PathBuf> {
    if is_root {
        Ok(PathBuf::from("/usr/share/applications"))
    } else {
        dirs::data_dir()
            .map(|p| p.join("applications"))
            .ok_or_else(|| {
                IiError::IoError(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "Cannot determine applications directory",
                ))
            })
    }
}

/// Install a tarball with progress bar and path sanitization
fn install_tar(archive: &Path, dest: &Path, format: UrlFormat) -> Result<()> {
    use bzip2::read::BzDecoder;
    use flate2::read::GzDecoder;
    use indicatif::{ProgressBar, ProgressStyle};
    use std::fs;
    use tar::Archive;
    use xz2::read::XzDecoder;
    use zstd::Decoder as ZstdDecoder;

    let file = fs::File::open(archive).map_err(IiError::IoError)?;
    let file_size = file.metadata().map_err(IiError::IoError)?.len();

    let decoder: Box<dyn Read> = match format {
        UrlFormat::TarGz => Box::new(GzDecoder::new(file)),
        UrlFormat::TarXz => Box::new(XzDecoder::new(file)),
        UrlFormat::TarBz2 => Box::new(BzDecoder::new(file)),
        UrlFormat::TarZst => {
            let decoder = ZstdDecoder::new(file).map_err(IiError::IoError)?;
            Box::new(decoder)
        }
        _ => Box::new(file),
    };

    // Create progress bar for extraction
    let pb = ProgressBar::new(file_size);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{prefix:.cyan} {msg}\n{bar:40} {bytes}/{total_bytes}")
            .expect("invalid progress template")
            .progress_chars("▓░"),
    );
    pb.set_prefix("Extracting");
    pb.set_message(
        archive
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "archive".to_string()),
    );

    let mut archive = Archive::new(decoder);
    archive.set_preserve_permissions(true);

    // Extract entries one by one with path sanitization
    for entry in archive
        .entries()
        .map_err(|e| IiError::PackageOperationFailed(format!("Failed to read archive: {}", e)))?
    {
        let mut entry = entry
            .map_err(|e| IiError::PackageOperationFailed(format!("Failed to read entry: {}", e)))?;

        let entry_path = entry.path().map_err(|e| {
            IiError::PackageOperationFailed(format!("Failed to get entry path: {}", e))
        })?;

        let relative = sanitize_archive_path(&entry_path)?;

        if relative.as_os_str().is_empty() {
            continue;
        }

        let target = dest.join(&relative);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(IiError::IoError)?;
        }

        entry
            .unpack(&target)
            .map_err(|e| IiError::PackageOperationFailed(format!("Failed to extract: {}", e)))?;

        // Ensure executable bit is preserved
        if target.is_file() {
            if let Ok(metadata) = std::fs::metadata(&target) {
                let mode = metadata.permissions().mode();
                if mode & 0o111 != 0 {
                    let perms = metadata.permissions();
                    std::fs::set_permissions(&target, perms).map_err(IiError::IoError)?;
                }
            }
        }

        pb.inc(entry.size());
    }

    pb.finish_with_message("Extraction complete");
    Ok(())
}

/// Install an AppImage
fn install_appimage(archive: &Path, dest: &Path) -> Result<()> {
    use std::fs;

    let filename = archive
        .file_name()
        .ok_or_else(|| IiError::InvalidPath(archive.to_path_buf()))?
        .to_string_lossy()
        .to_string();

    let dest_path = dest.join(&filename);

    fs::copy(archive, &dest_path).map_err(IiError::IoError)?;

    let perms = fs::metadata(&dest_path).map_err(IiError::IoError)?;
    let mut permissions = perms.permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&dest_path, permissions).map_err(IiError::IoError)?;

    Ok(())
}

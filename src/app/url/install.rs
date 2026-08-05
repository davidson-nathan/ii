//! URL package installation operations.

use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use crate::cli::output::Output;
use crate::cli::prompts::PromptBehavior;
use crate::cli::render::non_native::{
    phase, print_install_operation, print_install_result, InstallOperation, OpPhase,
};
use crate::config::Config;
use crate::core::cache::CacheManager;
use crate::core::errors::{IiError, Result};
use crate::core::history::{Action, History};
use crate::core::source::PackageSource;
use crate::infra::download::validate_download_url;
use crate::infra::progress::Spinner;
use crate::security::Security;
use sha2::Digest;

use super::types::UrlFormat;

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

    // HTTPS only by default; plain HTTP requires II_ALLOW_HTTP (local/air-gapped mirrors).
    validate_download_url(url).map_err(|e| {
        IiError::ConfigParseError(format!("Invalid URL for url: install: {}\nGot: {}", e, url))
    })?;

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
    let hash_str = crate::infra::encoding::hex_encode(&hash[..8]);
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

/// Check the download URL for architecture hints and warn on mismatch.
///
/// Scans the URL path for common architecture tokens (`arm64`, `x86_64`,
/// `amd64`, etc.). If one is found and it differs from the host architecture,
/// a warning is printed. This is advisory only -- some URLs are ambiguous or
/// contain mirror-names that happen to match an arch token.
fn check_url_architecture(url: &str) {
    let host_arch = std::env::consts::ARCH;

    // Ordered from most specific to least specific to minimise false positives.
    let arch_tokens: &[(&str, &str)] = &[
        ("aarch64", "aarch64"),
        ("x86_64", "x86_64"),
        ("arm64", "aarch64"),
        ("amd64", "x86_64"),
        ("i686", "i686"),
        ("i386", "i386"),
        ("x64", "x86_64"),
    ];

    let lower = url.to_ascii_lowercase();

    for (token, mapped_arch) in arch_tokens {
        if lower.contains(token) {
            if *mapped_arch != host_arch {
                eprintln!(
                    "  Warning: URL contains '{}' but host is {}. The download may not run.",
                    token, host_arch
                );
            }
            return;
        }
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

    // Advisory architecture hint check (warns before download).
    check_url_architecture(&url);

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
    let url_hash = crate::infra::encoding::hex_encode(&sha2::Sha256::digest(url.as_bytes())[..8]);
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

    // ── Early plan (paths known before download) ───────────────────────
    let is_root = Security::is_root();
    let install_root = get_install_root(is_root);
    let bin_dir = get_bin_dir(is_root);
    let install_dir = if slot_name == "default" {
        install_root.join(&package_name)
    } else {
        install_root.join(format!("{}-{}", package_name, slot_name))
    };
    let mode = if is_root { "system" } else { "user" };
    spinner.clear();
    print_install_operation(
        &out,
        &InstallOperation::new("url", &package_name)
            .source(url.clone())
            .slot(&slot_name)
            .target(install_dir.display().to_string())
            .asset(cache_filename.clone())
            .mode(mode)
            .dry_run(config.dry_run()),
    );

    if !already_downloaded {
        phase(&out, OpPhase::Downloading, Some(&url));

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
        spinner = Spinner::start_with_options("Using cached download...", config.spinner_options());
    }

    // ── 4. Detect actual format ────────────────────────────────────────
    spinner.set_message("Detecting package format...");
    let format = UrlFormat::from_path(&download_path);

    if format == UrlFormat::Unknown {
        return Err(IiError::PackageOperationFailed(
            "Could not detect package format. Supported: .tar.gz, .tar.xz, .tar.bz2, .tar.zst, .AppImage, .deb, .rpm".to_string(),
        ));
    }

    // ── 4b. Architecture validation ─────────────────────────────────────
    // For AppImages, verify the architecture matches the host so we catch
    // mismatches early instead of getting "exec format error" at runtime.
    if format == UrlFormat::AppImage {
        crate::app::common::elf_arch::check_elf_architecture(&download_path)?;
    }

    // ── 5. Ensure install paths exist ──────────────────────────────────
    std::fs::create_dir_all(&install_root)?;
    std::fs::create_dir_all(&bin_dir)?;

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

    // Stop the spinner before file operations so tar extraction's own
    // progress bar does not conflict with the spinner.
    spinner.clear();

    let extract_result = match format {
        UrlFormat::TarGz | UrlFormat::TarXz | UrlFormat::TarBz2 | UrlFormat::TarZst => {
            phase(&out, OpPhase::Extracting, None);
            install_tar(&download_path, &install_dir, format)
        }
        UrlFormat::AppImage => install_appimage(&download_path, &install_dir, &package_name),
        UrlFormat::Deb => {
            crate::backends::cross::install_deb_file(config, &download_path.to_string_lossy())
                .await?;
            // For deb/rpm, the system package manager handles installation
            // Record and return early
            phase(&out, OpPhase::Recording, None);
            history.record_install_cross(
                Action::Install,
                &package_name,
                PackageSource::Url,
                Some(&slot_name),
                None,
                None,
            )?;

            print_install_result(&out, &package_name, None, Some("url"));
            return Ok(());
        }
        UrlFormat::Rpm => {
            crate::backends::cross::install_rpm_file(config, &download_path.to_string_lossy())
                .await?;
            phase(&out, OpPhase::Recording, None);
            history.record_install_cross(
                Action::Install,
                &package_name,
                PackageSource::Url,
                Some(&slot_name),
                None,
                None,
            )?;

            print_install_result(&out, &package_name, None, Some("url"));
            return Ok(());
        }
        UrlFormat::Unknown => Err(IiError::PackageOperationFailed(
            "Unsupported format".to_string(),
        )),
    };

    // Handle extraction failure: restore backup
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
    phase(
        &out,
        OpPhase::Linking,
        Some(&format!("launcher -> {}", launcher_path.display())),
    );
    std::os::unix::fs::symlink(&main_binary, &launcher_path).map_err(IiError::IoError)?;

    // Clear spinner before interactive prompts (sandbox fix, desktop entry)
    spinner.clear();

    // ── 10. Chrome/Electron sandbox fix ────────────────────────────────
    if format == UrlFormat::AppImage {
        // AppImages bundle chrome-sandbox inside their embedded squashfs
        // filesystem. Extract it from the AppImage before fixing permissions.
        let appimage_path = install_dir.join(format!("{}.AppImage", package_name));
        crate::app::common::sandbox_fix::detect_appimage_sandbox_and_prompt(
            &appimage_path,
            &install_dir,
            prompt_behavior,
        );
    } else {
        // For extracted installs (tar), the sandbox fix scans the filesystem
        // tree where chrome-sandbox was unpacked as a regular file.
        let _ = crate::app::common::sandbox_fix::detect_and_prompt_sandbox_fix(
            &install_dir,
            prompt_behavior,
        );
    }

    // ── 11. Optionally create desktop entry ────────────────────────────
    // Always prompt for url: installs (user explicitly chose this app).
    // The is_likely_gui heuristic is bypassed so the prompt fires regardless
    // of whether the package name matches known GUI apps.
    phase(&out, OpPhase::Desktop, None);
    let desktop_entry_path = crate::app::common::desktop::maybe_create_desktop_entry(
        &package_name,
        Some(&slot_name),
        is_root,
        &launcher_path,
        create_desktop,
        true,
        prompt_behavior,
    )?;

    // ── 12. Record in history ──────────────────────────────────────────
    phase(&out, OpPhase::Recording, None);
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

    print_install_result(&out, &package_name, None, Some("url"));

    // Scan extract tree for shipped systemd units (url: is not a PM package)
    crate::app::common::service_detect::notify_if_service_required_from_tree(
        &package_name,
        &install_dir,
        prompt_behavior,
        &out,
    );

    Ok(())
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

/// Install an AppImage, renaming it to a package-name-based filename.
///
/// The cache file uses a hash-based name (`url_<hash>.AppImage`) to avoid
/// collisions across URLs. When copying to the install directory, we rename
/// it to `{package_name}.AppImage` so the file is identifiable and
/// `find_executable` can score it correctly.
fn install_appimage(archive: &Path, dest: &Path, package_name: &str) -> Result<()> {
    use std::fs;

    let dest_filename = format!("{}.AppImage", package_name);
    let dest_path = dest.join(&dest_filename);

    fs::copy(archive, &dest_path).map_err(IiError::IoError)?;

    let perms = fs::metadata(&dest_path).map_err(IiError::IoError)?;
    let mut permissions = perms.permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&dest_path, permissions).map_err(IiError::IoError)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::download::validate_download_url_with_allow_http;

    #[test]
    fn parse_url_target_accepts_https() {
        let (url, name) =
            parse_url_target("url:https://example.com/releases/mytool.tar.gz").unwrap();
        assert_eq!(url, "https://example.com/releases/mytool.tar.gz");
        assert_eq!(name, "mytool");
    }

    #[test]
    fn parse_url_target_rejects_http_by_default() {
        // parse_url_target uses env-based policy; assert the shared validator default path.
        let err = validate_download_url_with_allow_http("http://example.com/pkg.tar.gz", false)
            .unwrap_err();
        assert!(err.to_string().contains("HTTPS"));
    }

    #[test]
    fn extract_package_name_from_https_url() {
        assert_eq!(
            extract_package_name("https://cdn.example.com/download/stable/widget-1.0.tar.gz"),
            "widget-1.0"
        );
    }
}

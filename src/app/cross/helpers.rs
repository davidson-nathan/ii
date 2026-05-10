//! Helper functions for cross-distro package management.

use crate::app::git::{Architecture, AssetFormat, GitAsset};
use crate::cli::prompts::{Prompt, PromptBehavior};
use crate::config::Config;
use crate::core::errors::{IiError, Result};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Choose a git release asset from a list of assets.
/// This function is used by the git module but kept in cross for now
/// to avoid circular dependencies. It can be moved to git in a future refactor.
pub fn choose_git_release_asset<'a>(
    assets: &'a [GitAsset],
    recommended_asset_name: &str,
    git_options: &crate::app::git::GitInstallOptions,
    prompt_behavior: PromptBehavior,
) -> Result<&'a GitAsset> {
    if let Some(asset_option) = git_options.asset.as_deref() {
        return resolve_explicit_git_asset(assets, asset_option);
    }

    // Filter out unsupported/non-installable assets first so selection never lands
    // on an entry we can't install.
    let installable_assets: Vec<(usize, &GitAsset)> = assets
        .iter()
        .enumerate()
        .filter(|(_, asset)| is_installable_asset(asset))
        .collect();

    if installable_assets.is_empty() {
        return Err(IiError::PackageOperationFailed(format!(
            "No supported installable release assets found. Supported formats: {}",
            AssetFormat::supported_install_formats_display()
        )));
    }

    if prompt_behavior.auto_yes || prompt_behavior.no_confirm {
        return installable_assets
            .iter()
            .find(|(_, asset)| asset.name == recommended_asset_name)
            .map(|(_, asset)| *asset)
            .or_else(|| installable_assets.first().map(|(_, asset)| *asset))
            .ok_or_else(|| {
                IiError::PackageOperationFailed(
                    "No supported installable release assets found".to_string(),
                )
            });
    }

    let choices: Vec<String> = installable_assets
        .iter()
        .map(|(_, asset)| {
            let recommended = if asset.name == recommended_asset_name {
                " (recommended)"
            } else {
                ""
            };
            format!("{}{}", render_installable_asset_row(asset), recommended,)
        })
        .collect();

    // Find the recommended asset's index in the filtered list to use as default
    let default_index = installable_assets
        .iter()
        .position(|(_, asset)| asset.name == recommended_asset_name)
        .unwrap_or(0);

    let selected_index = Prompt::new("Select release asset to install:").select_with_default(
        &choices,
        false,
        false,
        default_index,
    )?;
    installable_assets
        .get(selected_index)
        .map(|(_, asset)| *asset)
        .ok_or_else(|| IiError::PackageOperationFailed("Invalid asset selection index".to_string()))
}

/// Check if an asset filename looks like an installable binary/package.
fn is_installable_asset(asset: &GitAsset) -> bool {
    if !asset.format.is_supported_install_format() {
        return false;
    }

    is_installable_asset_name(&asset.name)
}

fn is_installable_asset_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();

    // Non-installable extensions (metadata, signatures, checksums, blockmaps, text configs)
    const SKIP_EXTENSIONS: &[&str] = &[
        ".json",
        ".txt",
        ".toml",
        ".yaml",
        ".yml",
        ".sig",
        ".asc",
        ".pem",
        ".sign",
        ".blockmap",
        ".sha256",
        ".sha512",
        ".md5",
        ".sha1",
        ".checksum",
        ".hash",
    ];

    // Non-installable filename patterns
    const SKIP_SUFFIXES: &[&str] = &[
        ".tar.gz.sig",
        ".tar.xz.sig",
        ".tar.bz2.sig",
        ".deb.sig",
        ".rpm.sig",
        ".appimage.sig",
        ".dmg.sig",
        ".exe.sig",
    ];

    // Non-installable filename prefixes (update manifests, checksums)
    const SKIP_PREFIXES: &[&str] = &["sha256:", "sha512:", "md5:", "checksums"];

    for suffix in SKIP_SUFFIXES {
        if lower.ends_with(suffix) {
            return false;
        }
    }

    for ext in SKIP_EXTENSIONS {
        if lower.ends_with(ext) {
            return false;
        }
    }

    for prefix in SKIP_PREFIXES {
        if lower.starts_with(prefix) {
            return false;
        }
    }

    // Filter known metadata/update manifest filenames
    const SKIP_NAMES: &[&str] = &[
        "latest-linux.yml",
        "latest-mac.yml",
        "latest.yml",
        "latest.json",
        "latest-mac.json",
        "latest-linux.json",
    ];
    for skip_name in SKIP_NAMES {
        if lower == *skip_name {
            return false;
        }
    }

    true
}

/// Render a single asset row for the installable selection list.
fn render_installable_asset_row(asset: &GitAsset) -> String {
    use crate::infra::progress::format_size;
    let format_str = match asset.format {
        AssetFormat::TarGz => "tar.gz",
        AssetFormat::TarXz => "tar.xz",
        AssetFormat::TarBz2 => "tar.bz2",
        AssetFormat::TarZst => "tar.zst",
        AssetFormat::Zip => "zip",
        AssetFormat::Rpm => "rpm",
        AssetFormat::Deb => "deb",
        AssetFormat::AppImage => "AppImage",
        AssetFormat::Unknown => {
            // Detect common formats not covered by the enum
            let lower = asset.name.to_ascii_lowercase();
            if lower.ends_with(".dmg") {
                "dmg"
            } else if lower.ends_with(".exe") {
                "exe"
            } else if lower.ends_with(".zip") {
                "zip"
            } else if lower.ends_with(".msi") {
                "msi"
            } else {
                "unknown"
            }
        }
    };

    let arch_str = match &asset.architecture {
        Some(Architecture::X86_64) => "x86_64",
        Some(Architecture::Aarch64) => "aarch64",
        Some(Architecture::Armv7l) => "armv7l",
        Some(Architecture::Armhf) => "armhf",
        Some(Architecture::I686) => "i686",
        Some(Architecture::Unknown(v)) => v,
        None => "any",
    };

    let libc_str = match asset.libc {
        Some(crate::app::git::Libc::Gnu) => "gnu",
        Some(crate::app::git::Libc::Musl) => "musl",
        None => "",
    };

    let size_str = format_size(asset.size);

    if libc_str.is_empty() {
        format!(
            "{} [{} | {} | {}]",
            asset.name, format_str, arch_str, size_str
        )
    } else {
        format!(
            "{} [{} | {} | {} | {}]",
            asset.name, format_str, arch_str, libc_str, size_str
        )
    }
}

/// Resolve an explicitly requested git asset (by index or name).
fn resolve_explicit_git_asset<'a>(
    assets: &'a [GitAsset],
    asset_option: &str,
) -> Result<&'a GitAsset> {
    let selected = if let Ok(index) = asset_option.trim().parse::<usize>() {
        if index == 0 || index > assets.len() {
            return Err(IiError::PackageOperationFailed(format!(
                "Asset index {} is out of range (1-{})",
                index,
                assets.len()
            )));
        }
        assets
            .get(index - 1)
            .ok_or_else(|| IiError::PackageOperationFailed("Invalid asset index".to_string()))?
    } else {
        assets
            .iter()
            .find(|asset| asset.name == asset_option)
            .ok_or_else(|| {
                IiError::PackageOperationFailed(format!(
                    "Requested asset '{}' not found in release assets",
                    asset_option
                ))
            })?
    };

    if !selected.format.is_supported_install_format() {
        return Err(IiError::UnsupportedOperation(format!(
            "Unsupported asset format for '{}'. Supported formats: {}",
            selected.name,
            AssetFormat::supported_install_formats_display()
        )));
    }

    if !is_installable_asset_name(&selected.name) {
        return Err(IiError::PackageOperationFailed(format!(
            "Asset '{}' is not an installable payload",
            selected.name
        )));
    }

    Ok(selected)
}

/// Create a synthetic repository configuration for git releases.
pub fn synthetic_git_repo_config(
    _config: &Config,
    target: &crate::app::git::GitTarget,
    asset_format: AssetFormat,
) -> crate::config::RepoConfig {
    use crate::config::RepoType;

    let repo_type = match asset_format {
        AssetFormat::Deb => RepoType::Deb {
            dist: "stable".to_string(),
            component: "main".to_string(),
            key_url: None,
        },
        AssetFormat::Rpm => RepoType::Rpm { key_url: None },
        AssetFormat::TarGz | AssetFormat::TarXz | AssetFormat::TarBz2 | AssetFormat::Zip => {
            let archive_type = match asset_format {
                AssetFormat::TarGz => "tar.gz",
                AssetFormat::TarXz => "tar.xz",
                AssetFormat::TarBz2 => "tar.bz2",
                AssetFormat::Zip => "zip",
                _ => "tar.gz",
            };
            RepoType::Tarball {
                archive_type: archive_type.to_string(),
                install_path: "/opt".to_string(),
            }
        }
        AssetFormat::TarZst => RepoType::Zst {
            arch: "x86_64".to_string(),
        },
        AssetFormat::AppImage => RepoType::Tarball {
            archive_type: "AppImage".to_string(),
            install_path: "/opt".to_string(),
        },
        AssetFormat::Unknown => RepoType::Tarball {
            archive_type: "tar.gz".to_string(),
            install_path: "/opt".to_string(),
        },
    };

    let platform = match target.platform {
        crate::app::git::GitPlatform::GitHub => "github",
        crate::app::git::GitPlatform::GitLab => "gitlab",
    };

    let name = format!("git-{}-{}", platform, target.project_path.replace('/', "-"));

    crate::config::RepoConfig::new(name, repo_type, target.original_url.clone()).unwrap()
}

/// Check and fix Chromium sandbox permissions if needed.
pub fn check_and_fix_chromium_sandbox(install_dir: &Path) -> Result<()> {
    // Use the new centralized sandbox fix system
    use crate::app::common::sandbox_fix;
    let _ = sandbox_fix::detect_and_prompt_sandbox_fix(
        install_dir,
        crate::cli::prompts::PromptBehavior::default(),
    );
    Ok(())
}

/// Find the chrome-sandbox executable in the installation directory.
fn find_chrome_sandbox(install_dir: &Path) -> Option<PathBuf> {
    let sandbox_names = [
        "chrome-sandbox",
        "chrome-sandbox-bin",
        "chromium-sandbox",
        "google-chrome-sandbox",
    ];

    for name in &sandbox_names {
        let path = install_dir.join(name);
        if path.exists() {
            return Some(path);
        }
    }

    None
}

/// Find the best executable binary in a directory.
pub fn find_best_executable(
    dir: &Path,
    package_slug: &str,
    component: Option<&str>,
) -> Result<Option<PathBuf>> {
    if !dir.exists() {
        return Ok(None);
    }

    // If a component is specified, look for it first
    if let Some(comp) = component {
        let comp_path = dir.join(comp);
        if comp_path.exists() && is_probably_executable(&comp_path) {
            return Ok(Some(comp_path));
        }
    }

    // Look for executables matching the package slug
    let candidates = collect_executables(dir)?;

    // Score candidates based on name match
    let mut best_candidate: Option<(PathBuf, i32)> = None;

    for path in &candidates {
        let score = score_git_binary_candidate(path, package_slug);
        if let Some((_, best_score)) = &best_candidate {
            if score > *best_score {
                best_candidate = Some((path.clone(), score));
            }
        } else {
            best_candidate = Some((path.clone(), score));
        }
    }

    Ok(best_candidate.map(|(path, _)| path))
}

/// Collect all executable files in a directory.
fn collect_executables(dir: &Path) -> Result<Vec<PathBuf>> {
    use std::fs;

    let mut executables = Vec::new();

    let entries = fs::read_dir(dir)?;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        if path.is_file() && is_probably_executable(&path) {
            executables.push(path);
        }
    }

    Ok(executables)
}

/// Check if a file is probably an executable.
fn is_probably_executable(path: &Path) -> bool {
    use std::fs;

    if let Ok(metadata) = fs::metadata(path) {
        let permissions = metadata.permissions();
        let mode = permissions.mode();

        // Check if execute bit is set
        if mode & 0o111 != 0 {
            return true;
        }
    }

    // Check filename for executable patterns
    if let Some(name) = path.file_name() {
        if let Some(name_str) = name.to_str() {
            return looks_like_binary_name(name_str);
        }
    }

    false
}

/// Score a binary candidate based on how well it matches the package slug.
fn score_git_binary_candidate(path: &Path, package_slug: &str) -> i32 {
    let file_name = match path.file_name() {
        Some(name) => name.to_string_lossy().to_string(),
        None => return 0,
    };

    let mut score = 0;

    // Exact match
    if file_name == package_slug {
        score += 100;
    }

    // Contains package slug
    if file_name.contains(package_slug) {
        score += 50;
    }

    // Common executable patterns
    if looks_like_binary_name(&file_name) {
        score += 10;
    }

    score
}

/// Check if a filename looks like a binary name.
fn looks_like_binary_name(name_lower: &str) -> bool {
    // Must not have non-binary extensions
    if is_non_binary_extension(name_lower) {
        return false;
    }

    // Must have common binary name patterns
    is_common_binary_name(name_lower)
}

/// Check if a filename has a non-binary extension.
fn is_non_binary_extension(name_lower: &str) -> bool {
    const NON_BINARY_EXTS: &[&str] = &[
        ".txt", ".md", ".rst", ".log", ".conf", ".yaml", ".yml", ".json", ".toml", ".xml", ".html",
        ".css", ".js", ".ts", ".py", ".rb", ".sh", ".bash", ".zsh", ".fish", ".1", ".2", ".3",
        ".4", ".5", ".6", ".7", ".8", ".n", ".l", ".man",
    ];

    for ext in NON_BINARY_EXTS {
        if name_lower.ends_with(ext) {
            return true;
        }
    }

    false
}

/// Check if a filename has common binary name patterns.
fn is_common_binary_name(name_lower: &str) -> bool {
    // Must contain at least one alphanumeric character
    if !name_lower.chars().any(|c| c.is_alphanumeric()) {
        return false;
    }

    // Common binary prefixes
    const BINARY_PREFIXES: &[&str] = &["run", "start", "launch", "exec", "bin", "lib", "app"];

    // Common binary suffixes
    const BINARY_SUFFIXES: &[&str] = &[
        "bin",
        "run",
        "exe",
        "app",
        "daemon",
        "server",
        "client",
        "agent",
        "proxy",
        "driver",
        "manager",
        "controller",
        "service",
        "process",
        "worker",
        "node",
    ];

    for prefix in BINARY_PREFIXES {
        if name_lower.starts_with(prefix) {
            return true;
        }
    }

    for suffix in BINARY_SUFFIXES {
        if name_lower.ends_with(suffix) {
            return true;
        }
    }

    // If no pattern matched, still consider it a binary if it has no extension
    // or a binary extension
    !name_lower.contains('.') || name_lower.ends_with(".bin")
}

/// Make a file executable.
pub fn make_file_executable(path: &Path) -> std::io::Result<()> {
    use std::fs;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let metadata = fs::metadata(path)?;
        let mut permissions = metadata.permissions();
        permissions.set_mode(metadata.permissions().mode() | 0o755);
        fs::set_permissions(path, permissions)?;
    }
    #[cfg(not(unix))]
    {
        // On Windows, files don't have execute permissions in the same way
        let _ = path;
    }
    Ok(())
}

/// Make all binaries in an installation directory executable.
pub fn make_binaries_executable(install_dir: &Path, package_slug: &str) -> Result<()> {
    use std::fs;

    if !install_dir.exists() {
        return Ok(());
    }

    let entries = fs::read_dir(install_dir)?;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        if path.is_file() && should_make_file_executable(&path, package_slug)? {
            make_file_executable(&path)?;
        }
    }

    Ok(())
}

/// Check if a file should be made executable.
fn should_make_file_executable(file_path: &Path, _package_slug: &str) -> Result<bool> {
    let file_name = match file_path.file_name() {
        Some(name) => name.to_string_lossy().to_string(),
        None => return Ok(false),
    };

    // Don't make non-executable files executable
    if is_non_binary_extension(&file_name.to_ascii_lowercase()) {
        return Ok(false);
    }

    // Check if it's probably executable content
    if !is_probably_executable_content(file_path)? {
        return Ok(false);
    }

    Ok(true)
}

/// Check if a file contains probably executable content (not text).
fn is_probably_executable_content(path: &Path) -> Result<bool> {
    use std::fs::File;
    use std::io::Read;

    let mut file = File::open(path)?;
    let mut buffer = [0; 512];

    let bytes_read = file.read(&mut buffer)?;

    if bytes_read == 0 {
        return Ok(false);
    }

    // Check for shebang
    if buffer.starts_with(b"#!") {
        return Ok(true);
    }

    // Check for ELF magic
    if buffer.starts_with(b"\x7fELF") {
        return Ok(true);
    }

    // Check for Mach-O binary
    if buffer.starts_with(b"\xfe\xed\xfa") || buffer.starts_with(b"\xce\xfa\xed\xfe") {
        return Ok(true);
    }

    // Check for PE/COFF (Windows .exe)
    if buffer.starts_with(b"MZ") {
        return Ok(true);
    }

    // If it looks like text, assume it's not executable
    let text_content = std::str::from_utf8(&buffer[..bytes_read]);
    if text_content.is_ok() {
        // It's valid UTF-8, likely text
        // But scripts with shebang are also valid UTF-8
        if buffer.starts_with(b"#!") {
            return Ok(true);
        }
        return Ok(false);
    }

    // Binary content
    Ok(true)
}

/// Capitalize the first letter of a string.
pub fn smart_capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

/// Check if a package is likely a GUI application based on name patterns.
pub fn is_likely_gui_app(package_name: &str, asset_name: Option<&str>) -> bool {
    let name_lower = package_name.to_ascii_lowercase();

    // Common GUI package patterns
    let gui_keywords = [
        "gtk",
        "qt",
        "gui",
        "window",
        "viewer",
        "editor",
        "browser",
        "firefox",
        "chrome",
        "chromium",
        "opera",
        "edge",
        "safari",
        "gimp",
        "inkscape",
        "blender",
        "vlc",
        "mpv",
        "audacity",
        "libreoffice",
        "openoffice",
        "thunderbird",
        "evolution",
        "nautilus",
        "dolphin",
        "thunar",
        "pcmanfm",
        " gnome ",
        " kde ",
        " xfce ",
        " lxqt ",
        " mate ",
        " cinnamon",
    ];

    for keyword in &gui_keywords {
        if name_lower.contains(keyword) {
            return true;
        }
    }

    // Check asset name if provided
    if let Some(asset) = asset_name {
        let asset_lower = asset.to_ascii_lowercase();
        if asset_lower.contains("appimage") || asset_lower.ends_with(".desktop") {
            return true;
        }
    }

    false
}

/// Prompt user for desktop entry creation preference.
pub fn prompt_for_desktop_creation(package_name: &str, is_likely_gui: bool) -> Result<bool> {
    use crate::cli::prompts::Prompt;

    if !is_likely_gui {
        return Ok(false);
    }

    let prompt = Prompt::new(format!("Create desktop entry for '{}'?", package_name));

    let choices = vec!["Yes".to_string(), "No".to_string()];
    let selected = prompt.select(&choices, false, false)?;

    Ok(selected == 0)
}

/// Check if repository type matches a filter string.
pub fn repo_types_match(repo_type: &str, filter: &str) -> bool {
    let repo_lower = repo_type.to_ascii_lowercase();
    let filter_lower = filter.to_ascii_lowercase();

    // Direct match
    if repo_lower == filter_lower {
        return true;
    }

    // Category matches
    match filter_lower.as_str() {
        "deb" => repo_lower.starts_with("deb"),
        "rpm" => repo_lower.starts_with("rpm"),
        "tar" => repo_lower.contains("tar"),
        "zst" => repo_lower.contains("zst"),
        "git" => repo_lower.starts_with("git"),
        _ => false,
    }
}

/// Get repo type for history entries.
pub fn repo_type_for_history(repo_type: &str) -> String {
    repo_type.to_string()
}

/// Find a package in repositories.
pub fn find_package_in_repos(
    _config: &Config,
    _package_name: &str,
) -> Result<Option<crate::core::models::package_info::PackageInfo>> {
    // This is a placeholder implementation
    // The real implementation would search through configured repositories
    Ok(None)
}

/// Write a launcher script (symlink) for a package.
///
/// Creates a symlink from launcher_path pointing to executable_path.
pub fn write_launcher_script(
    launcher_path: &Path,
    _package_name: &str,
    executable_path: &Path,
) -> Result<()> {
    // Remove existing link/file if present
    if launcher_path.exists() || launcher_path.is_symlink() {
        if launcher_path.is_dir() && !launcher_path.is_symlink() {
            std::fs::remove_dir_all(launcher_path)?;
        } else {
            std::fs::remove_file(launcher_path)?;
        }
    }

    // Create symlink
    std::os::unix::fs::symlink(executable_path, launcher_path)
        .map_err(crate::core::errors::IiError::IoError)
}

/// Write a desktop entry for a GUI application.
///
/// `display_name` overrides the `Name=` field inside the desktop file.
/// When `None`, `package_name` is used as-is. Pass `Some("name (slot)")`
/// when installing into a non-default slot so the desktop launcher shows
/// a human-readable label like "code (v1.110.0)".
pub fn write_desktop_entry(
    package_name: &str,
    desktop_path: &Path,
    launcher_path: &Path,
    display_name: Option<&str>,
) -> Result<()> {
    let name = display_name.unwrap_or(package_name);
    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={}\n\
         Exec={} %F\n\
         Terminal=false\n\
         Categories=Utility;\n",
        name,
        launcher_path.display()
    );

    std::fs::write(desktop_path, content).map_err(crate::core::errors::IiError::IoError)
}

/// Generate a PKGBUILD for cross-installation (Arch-specific).
pub fn generate_pkgbuild_for_cross(
    package_info: &crate::core::models::package_info::PackageInfo,
    install_dir: &Path,
) -> Result<String> {
    use crate::builder::pkgbuild::PkgBuildGenerator;

    let filename = &package_info.filename;
    let pkg_path = install_dir.join(filename);

    // Determine format from file extension
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".deb") {
        PkgBuildGenerator::generate_deb_pkgbuild(&package_info.name, package_info, &pkg_path)
    } else if lower.ends_with(".rpm") {
        PkgBuildGenerator::generate_rpm_pkgbuild(&package_info.name, package_info, &pkg_path)
    } else {
        PkgBuildGenerator::generate_tarball_pkgbuild(&package_info.name, package_info, &pkg_path)
    }
}

#[cfg(test)]
mod tests {
    use super::choose_git_release_asset;
    use crate::app::git::{GitAsset, GitInstallOptions};
    use crate::cli::prompts::PromptBehavior;

    fn asset(name: &str) -> GitAsset {
        GitAsset::from_name_and_url(
            name.to_string(),
            format!("https://example.com/{}", name),
            1024,
        )
    }

    #[test]
    fn choose_git_release_asset_auto_yes_skips_unsupported_assets() {
        let assets = vec![asset("tool-x64.dmg"), asset("tool-x86_64.AppImage")];

        let selected = choose_git_release_asset(
            &assets,
            "tool-x64.dmg",
            &GitInstallOptions::default(),
            PromptBehavior::new(true, false),
        )
        .expect("select supported asset");

        assert_eq!(selected.name, "tool-x86_64.AppImage");
    }

    #[test]
    fn choose_git_release_asset_explicit_unsupported_asset_fails_fast() {
        let assets = vec![asset("tool-x64.dmg"), asset("tool-x86_64.AppImage")];

        let options = GitInstallOptions {
            asset: Some("1".to_string()),
            ..GitInstallOptions::default()
        };

        let err = choose_git_release_asset(
            &assets,
            "tool-x86_64.AppImage",
            &options,
            PromptBehavior::default(),
        )
        .expect_err("unsupported format should fail");

        assert!(format!("{err}").contains("Unsupported asset format"));
    }
}

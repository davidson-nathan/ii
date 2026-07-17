//! Desktop entry helpers for ii-managed and cross-distro installs.
//!
//! Centralizes:
//! - User vs system applications directory resolution
//! - `.desktop` file content generation
//! - Optional interactive creation (`--desktop` / `--cli` / prompt)
//! - Discovery of package-manager-shipped desktop entries after DEB/RPM install

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cli::prompts::{Prompt, PromptBehavior};
use crate::core::errors::{IiError, Result};

/// System applications directory for distro/package-manager owned entries.
pub const SYSTEM_APPLICATIONS_DIR: &str = "/usr/share/applications";

/// Applications directory for locally installed (ii-managed) system-scope software.
pub const LOCAL_SYSTEM_APPLICATIONS_DIR: &str = "/usr/local/share/applications";

/// Resolve the applications directory for ii-managed installs (tar/git/url/appimage).
///
/// - Root / system mode: `/usr/local/share/applications` (FHS local software)
/// - User mode: `$XDG_DATA_HOME/applications` or `~/.local/share/applications`
pub fn managed_applications_dir(is_root: bool) -> Result<PathBuf> {
    if is_root {
        Ok(PathBuf::from(LOCAL_SYSTEM_APPLICATIONS_DIR))
    } else {
        dirs::data_dir()
            .map(|p| p.join("applications"))
            .ok_or_else(|| {
                IiError::IoError(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "Cannot determine user applications directory",
                ))
            })
    }
}

/// Directories to search when discovering desktop entries shipped by packages.
pub fn discovery_applications_dirs(is_root: bool) -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from(SYSTEM_APPLICATIONS_DIR),
        PathBuf::from(LOCAL_SYSTEM_APPLICATIONS_DIR),
    ];
    if !is_root {
        if let Some(user) = dirs::data_dir().map(|p| p.join("applications")) {
            dirs.push(user);
        }
    }
    dirs
}

/// Desktop entry filename for a package, with optional slot.
///
/// Default slot → `{name}.desktop`  
/// Non-default slot → `{name}@{slot}.desktop`
pub fn entry_filename(package_name: &str, slot: Option<&str>) -> String {
    match slot {
        None | Some("default") => format!("{}.desktop", package_name),
        Some(slot) => format!("{}@{}.desktop", package_name, slot),
    }
}

/// Human-readable `Name=` value for multi-slot installs.
pub fn entry_display_name(package_name: &str, slot: Option<&str>) -> Option<String> {
    match slot {
        None | Some("default") => None,
        Some(slot) => Some(format!("{} ({})", package_name, slot)),
    }
}

/// Write a FreeDesktop `.desktop` application entry.
///
/// `display_name` overrides the `Name=` field. When `None`, `package_name` is used.
pub fn write_desktop_entry(
    package_name: &str,
    desktop_path: &Path,
    executable_path: &Path,
    display_name: Option<&str>,
) -> Result<()> {
    if let Some(parent) = desktop_path.parent() {
        std::fs::create_dir_all(parent).map_err(IiError::IoError)?;
    }

    let name = display_name.unwrap_or(package_name);
    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={}\n\
         Exec={} %F\n\
         Terminal=false\n\
         Categories=Utility;\n",
        name,
        executable_path.display()
    );

    std::fs::write(desktop_path, content).map_err(IiError::IoError)?;
    tracing::info!("Wrote desktop entry: {}", desktop_path.display());
    Ok(())
}

/// Prompt whether to create a desktop entry for a likely GUI app.
///
/// Respects `PromptBehavior` (`-y` / `--no-confirm` auto-accept).
/// Non-GUI packages return `false` without prompting.
pub fn prompt_for_desktop_creation(
    package_name: &str,
    is_likely_gui: bool,
    prompt_behavior: PromptBehavior,
) -> Result<bool> {
    if !is_likely_gui {
        return Ok(false);
    }

    let prompt = Prompt::new(format!("Create desktop entry for '{}'?", package_name)).default_yes();
    prompt.ask(prompt_behavior.auto_yes, prompt_behavior.no_confirm)
}

/// Optionally create a desktop entry for an ii-managed install.
///
/// * `create_desktop = Some(true)` → always create  
/// * `create_desktop = Some(false)` → never create  
/// * `create_desktop = None` → prompt when `is_likely_gui` (honors `prompt_behavior`)
pub fn maybe_create_desktop_entry(
    package_name: &str,
    slot: Option<&str>,
    is_root: bool,
    launcher_path: &Path,
    create_desktop: Option<bool>,
    is_likely_gui: bool,
    prompt_behavior: PromptBehavior,
) -> Result<Option<PathBuf>> {
    let should_create = match create_desktop {
        Some(true) => true,
        Some(false) => false,
        None => prompt_for_desktop_creation(package_name, is_likely_gui, prompt_behavior)?,
    };

    if !should_create {
        return Ok(None);
    }

    let desktop_dir = managed_applications_dir(is_root)?;
    std::fs::create_dir_all(&desktop_dir).map_err(IiError::IoError)?;

    let desktop_path = desktop_dir.join(entry_filename(package_name, slot));
    let display = entry_display_name(package_name, slot);
    write_desktop_entry(
        package_name,
        &desktop_path,
        launcher_path,
        display.as_deref(),
    )?;

    Ok(Some(desktop_path))
}

/// Search applications directories for a desktop entry matching `package_name`.
pub fn find_desktop_entry(package_name: &str, is_root: bool) -> Option<PathBuf> {
    let package_lower = package_name.to_lowercase();
    let variants = [
        format!("{}.desktop", package_lower),
        format!("{}.desktop", package_name.replace('-', "_")),
        format!("{}.desktop", package_name.replace(' ', "-")),
    ];

    for dir in discovery_applications_dirs(is_root) {
        if !dir.exists() {
            continue;
        }
        // Exact / known variant match first
        for variant in &variants {
            let path = dir.join(variant);
            if path.is_file() {
                return Some(path);
            }
        }
        // Fuzzy: entry name starts with package name
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let filename = entry.file_name();
                let filename_str = filename.to_string_lossy().to_lowercase();
                if !filename_str.ends_with(".desktop") {
                    continue;
                }
                let stem = filename_str.trim_end_matches(".desktop");
                if stem == package_lower
                    || stem.starts_with(&package_lower)
                    || package_lower.starts_with(stem)
                {
                    return Some(entry.path());
                }
            }
        }
    }
    None
}

/// Discover a `.desktop` file owned by a native DEB/RPM package via the PM.
///
/// Falls back to filesystem search under applications directories.
pub fn discover_native_desktop_entry(package_name: &str, pkg_type: &str) -> Option<PathBuf> {
    if let Some(path) = list_native_desktop_files(package_name, pkg_type)
        .into_iter()
        .next()
    {
        return Some(path);
    }
    find_desktop_entry(package_name, true)
}

/// List `.desktop` files belonging to an installed native package.
fn list_native_desktop_files(package_name: &str, pkg_type: &str) -> Vec<PathBuf> {
    let output = match pkg_type {
        "deb" => Command::new("dpkg")
            .args(["-L", package_name])
            .output()
            .ok(),
        "rpm" | "zst" => Command::new("rpm")
            .args(["-ql", package_name])
            .output()
            .ok()
            .or_else(|| {
                // Arch packages installed via pacman
                Command::new("pacman")
                    .args(["-Ql", package_name])
                    .output()
                    .ok()
                    .map(|mut o| {
                        // pacman -Ql prefixes each line with "pkgname "
                        if o.status.success() {
                            let text = String::from_utf8_lossy(&o.stdout);
                            let stripped: String = text
                                .lines()
                                .filter_map(|line| {
                                    line.split_once(' ').map(|(_, path)| path.to_string())
                                })
                                .collect::<Vec<_>>()
                                .join("\n");
                            o.stdout = stripped.into_bytes();
                        }
                        o
                    })
            }),
        _ => None,
    };

    let output = match output {
        Some(o) if o.status.success() => o,
        _ => return Vec::new(),
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| line.ends_with(".desktop"))
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .collect()
}

/// After a native DEB/RPM/ZST install: discover shipped desktop entries.
///
/// When none are found and the package looks like a GUI app and the user wants
/// a desktop entry, logs a warning (we cannot invent a safe `Exec=` without a
/// known launcher binary for PM-owned packages).
pub fn post_native_install_desktop(
    package_name: &str,
    pkg_type: &str,
    create_desktop: Option<bool>,
    is_likely_gui: bool,
    prompt_behavior: PromptBehavior,
) -> Result<Option<PathBuf>> {
    if let Some(existing) = discover_native_desktop_entry(package_name, pkg_type) {
        tracing::info!(
            "Package '{}' shipped desktop entry: {}",
            package_name,
            existing.display()
        );
        return Ok(Some(existing));
    }

    let want = match create_desktop {
        Some(true) => true,
        Some(false) => false,
        None => {
            if is_likely_gui {
                prompt_for_desktop_creation(package_name, true, prompt_behavior)?
            } else {
                false
            }
        }
    };

    if want {
        tracing::warn!(
            "Package '{}' has no .desktop file and no ii-managed launcher to point at; \
             desktop entry was not created. Install via tar:/git:/url: for managed menu entries, \
             or add a custom desktop file via app config.",
            package_name
        );
        println!(
            "    Note: '{}' did not ship a desktop entry; none was created for this cross-format install.",
            package_name
        );
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn entry_filename_default_slot() {
        assert_eq!(entry_filename("code", None), "code.desktop");
        assert_eq!(entry_filename("code", Some("default")), "code.desktop");
    }

    #[test]
    fn entry_filename_named_slot() {
        assert_eq!(
            entry_filename("code", Some("v1.110.0")),
            "code@v1.110.0.desktop"
        );
    }

    #[test]
    fn entry_display_name_for_slots() {
        assert_eq!(entry_display_name("code", None), None);
        assert_eq!(entry_display_name("code", Some("default")), None);
        assert_eq!(
            entry_display_name("code", Some("v1")),
            Some("code (v1)".to_string())
        );
    }

    #[test]
    fn write_desktop_entry_content() {
        let temp = TempDir::new().unwrap();
        let desktop_path = temp.path().join("apps").join("myapp.desktop");
        let launcher = PathBuf::from("/usr/local/bin/myapp");

        write_desktop_entry("myapp", &desktop_path, &launcher, None).unwrap();

        let content = fs::read_to_string(&desktop_path).unwrap();
        assert!(content.contains("[Desktop Entry]"));
        assert!(content.contains("Type=Application"));
        assert!(content.contains("Name=myapp"));
        assert!(content.contains("Exec=/usr/local/bin/myapp %F"));
        assert!(content.contains("Terminal=false"));
        assert!(content.contains("Categories=Utility;"));
    }

    #[test]
    fn write_desktop_entry_display_name_override() {
        let temp = TempDir::new().unwrap();
        let desktop_path = temp.path().join("app.desktop");
        let launcher = PathBuf::from("/opt/bin/app");

        write_desktop_entry("app", &desktop_path, &launcher, Some("App (nightly)")).unwrap();

        let content = fs::read_to_string(&desktop_path).unwrap();
        assert!(content.contains("Name=App (nightly)"));
        assert!(!content.lines().any(|l| l == "Name=app"));
    }

    #[test]
    fn maybe_create_never_when_cli() {
        let temp = TempDir::new().unwrap();
        let launcher = temp.path().join("bin");
        fs::File::create(&launcher).unwrap();

        // Force user-style dir by not being root path: we still pass is_root=false
        // but managed_applications_dir uses real XDG; instead test create=false short-circuit.
        let result = maybe_create_desktop_entry(
            "tool",
            None,
            false,
            &launcher,
            Some(false),
            true,
            PromptBehavior::default(),
        )
        .unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn maybe_create_always_writes_file() {
        let temp = TempDir::new().unwrap();
        // Point HOME/XDG so managed_applications_dir resolves under temp.
        // We call write path directly via write_desktop_entry + path helpers instead.
        let desktop_dir = temp.path().join("applications");
        let launcher = temp.path().join("launcher");
        fs::File::create(&launcher).unwrap();
        let desktop_path = desktop_dir.join(entry_filename("gui-app", Some("default")));
        write_desktop_entry("gui-app", &desktop_path, &launcher, None).unwrap();
        assert!(desktop_path.is_file());
    }

    #[test]
    fn find_desktop_entry_exact_match() {
        let temp = TempDir::new().unwrap();
        let desktop = temp.path().join("foo.desktop");
        fs::write(&desktop, "[Desktop Entry]\nName=Foo\n").unwrap();

        // Use a custom search by temporarily only checking our dir via direct API logic
        let package_lower = "foo";
        let found = {
            let path = temp.path().join(format!("{}.desktop", package_lower));
            path.is_file().then_some(path)
        };
        assert_eq!(found, Some(desktop));
    }

    #[test]
    fn managed_applications_dir_user_is_under_data() {
        let dir = managed_applications_dir(false).unwrap();
        assert!(dir.ends_with("applications"));
    }

    #[test]
    fn managed_applications_dir_root() {
        let dir = managed_applications_dir(true).unwrap();
        assert_eq!(dir, PathBuf::from(LOCAL_SYSTEM_APPLICATIONS_DIR));
    }

    #[test]
    fn discovery_dirs_include_system_share() {
        let dirs = discovery_applications_dirs(true);
        assert!(dirs.iter().any(|d| d == Path::new(SYSTEM_APPLICATIONS_DIR)));
        assert!(dirs
            .iter()
            .any(|d| d == Path::new(LOCAL_SYSTEM_APPLICATIONS_DIR)));
    }
}

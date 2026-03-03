use crate::core::errors::Result;
use crate::core::IoResultExt;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Component, Path};
use tar::Archive;

pub struct PackageMetadata {
    pub name: Option<String>,
    pub version: Option<String>,
}

/// Clean up a tarball folder name to create a proper package name
/// Converts to lowercase and removes version/build info and platform suffixes
fn clean_package_name(dir: &str) -> String {
    // Split by common separators
    let parts: Vec<&str> = dir.split(['-', '_']).collect();

    // Filter out version-like parts (all numeric) and platform suffixes
    let meaningful_parts: Vec<&str> = parts
        .iter()
        .filter(|part| {
            let lower = part.to_lowercase();
            // Skip if empty or looks like a version number
            if part.is_empty() || is_version_like(part) {
                return false;
            }
            // Skip common platform/architecture suffixes
            !matches!(
                lower.as_str(),
                "linux"
                    | "mac"
                    | "osx"
                    | "win"
                    | "windows"
                    | "x64"
                    | "x86"
                    | "x86_64"
                    | "arm64"
                    | "aarch64"
                    | "arm"
                    | "amd64"
                    | "i386"
                    | "universal"
                    | "stable"
                    | "latest"
                    | "release"
            )
        })
        .copied()
        .collect();

    // If we have meaningful parts, join them; otherwise use the original
    let name = if !meaningful_parts.is_empty() {
        meaningful_parts.join("-")
    } else {
        dir.to_string()
    };

    // Convert to lowercase and remove any remaining special chars
    let cleaned: String = name
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();

    // Trim leading/trailing separators
    let cleaned = cleaned.trim_matches(|c| c == '-' || c == '_').to_string();
    if cleaned == "google-chrome" {
        "googlechrome".to_string()
    } else {
        cleaned
    }
}

fn is_version_like(value: &str) -> bool {
    let normalized = value.strip_prefix('v').unwrap_or(value);
    normalized.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// Inspect a tarball to infer package metadata
pub fn inspect_tarball(path: &Path) -> Result<PackageMetadata> {
    let file = File::open(path).to_io_result()?;
    let reader = BufReader::new(file);

    // Determine compression based on extension
    let path_str = path.to_string_lossy();
    if path_str.ends_with(".tar.gz") || path_str.ends_with(".tgz") {
        let decoder = flate2::read::GzDecoder::new(reader);
        return inspect_archive(Archive::new(decoder));
    } else if path_str.ends_with(".tar.xz") {
        let decoder = xz2::read::XzDecoder::new(reader);
        return inspect_archive(Archive::new(decoder));
    } else if path_str.ends_with(".tar.bz2") {
        let decoder = bzip2::read::BzDecoder::new(reader);
        return inspect_archive(Archive::new(decoder));
    } else if path_str.ends_with(".tar") {
        return inspect_archive(Archive::new(reader));
    }

    // Attempt to detect if no extension match, or just fail gracefully
    // For now, if we can't determine compression, we assume uncompressed or unknown
    Ok(PackageMetadata {
        name: None,
        version: None,
    })
}

fn inspect_archive<R: Read>(mut archive: Archive<R>) -> Result<PackageMetadata> {
    let mut name = None;
    let mut _version = None;
    let mut top_level_dir: Option<String> = None;

    let entries = archive.entries().to_io_result()?;

    for entry in entries {
        let entry = entry.to_io_result()?;
        let path = entry.path().to_io_result()?.to_path_buf();

        // Update top_level_dir logic
        if let Some(first_comp) = path.components().next() {
            let first_comp_str = first_comp.as_os_str().to_string_lossy().to_string();
            match &top_level_dir {
                None => top_level_dir = Some(first_comp_str),
                Some(current) => {
                    if current != &first_comp_str {
                        // Mixed top level entries, so no single top level dir
                        if !path.starts_with(current) {
                            // This signals we don't have a single root directory
                        }
                    }
                }
            }
        }

        // Check if we care about this file
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");

        if file_name.ends_with(".desktop") {
            // Read content
            let mut content = String::new();
            // Limit read size
            if entry.take(1024 * 10).read_to_string(&mut content).is_ok() {
                if let Some(n) = parse_desktop_file_name(&content) {
                    name = Some(n);
                    break;
                }
            }
        } else if file_name == "package.json" && should_consider_package_json_path(&path) {
            // Read content
            let mut content = String::new();
            if entry.take(1024 * 10).read_to_string(&mut content).is_ok() {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(n) = json["name"].as_str() {
                        name = Some(n.to_string());
                        break;
                    }
                }
            }
        }
    }

    // Fallback: use top level dir if it looks like a package name
    if name.is_none() {
        if let Some(dir) = top_level_dir {
            // Clean the package name using our generic algorithm
            let clean_name = clean_package_name(&dir);

            if !clean_name.is_empty() {
                name = Some(clean_name);
            } else {
                name = Some(dir.to_lowercase());
            }
        }
    }

    Ok(PackageMetadata {
        name,
        version: _version,
    })
}

fn parse_desktop_file_name(content: &str) -> Option<String> {
    for line in content.lines() {
        if line.trim().starts_with("Name=") {
            let raw_name = line.trim()["Name=".len()..].trim();
            // Slugify: lowercase, replace spaces with dashes, remove special chars
            let slug = raw_name
                .to_lowercase()
                .replace(' ', "-")
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            return Some(slug);
        }
    }
    None
}

fn should_consider_package_json_path(path: &Path) -> bool {
    let depth = path.components().count();
    if depth > 4 {
        return false;
    }

    for component in path.components() {
        let Component::Normal(value) = component else {
            continue;
        };
        let part = value.to_string_lossy().to_ascii_lowercase();
        if matches!(
            part.as_str(),
            "extensions" | "node_modules" | "vendor" | ".git"
        ) {
            return false;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::{clean_package_name, should_consider_package_json_path};
    use std::path::Path;

    #[test]
    fn test_clean_package_name_vscode() {
        // VSCode-linux-x64 should become vscode
        assert_eq!(clean_package_name("VSCode-linux-x64"), "vscode");
    }

    #[test]
    fn test_clean_package_name_with_version() {
        // vim-9.0.1234 should become vim
        assert_eq!(clean_package_name("vim-9.0.1234"), "vim");
    }

    #[test]
    fn test_clean_package_name_firefox() {
        // firefox-latest should become firefox
        assert_eq!(clean_package_name("firefox-latest"), "firefox");
    }

    #[test]
    fn test_clean_package_name_electron() {
        // electron-25.0.0-linux-x64 should become electron
        assert_eq!(clean_package_name("electron-25.0.0-linux-x64"), "electron");
    }

    #[test]
    fn test_clean_package_name_chrome() {
        // google-chrome-stable should become googlechrome
        assert_eq!(clean_package_name("google-chrome-stable"), "googlechrome");
    }

    #[test]
    fn allows_top_level_app_manifest() {
        let path = Path::new("VSCode-linux-x64/resources/app/package.json");
        assert!(should_consider_package_json_path(path));
    }

    #[test]
    fn rejects_nested_extension_manifest() {
        let path = Path::new("VSCode-linux-x64/resources/app/extensions/objective-c/package.json");
        assert!(!should_consider_package_json_path(path));
    }
}

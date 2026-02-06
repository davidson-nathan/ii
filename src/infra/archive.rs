use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use tar::Archive;
use crate::core::errors::{IiError, Result};

pub struct PackageMetadata {
    pub name: Option<String>,
    pub version: Option<String>,
}

/// Inspect a tarball to infer package metadata
pub fn inspect_tarball(path: &Path) -> Result<PackageMetadata> {
    let file = File::open(path).map_err(IiError::IoError)?;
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
    Ok(PackageMetadata { name: None, version: None })
}

fn inspect_archive<R: Read>(mut archive: Archive<R>) -> Result<PackageMetadata> {
    let mut name = None;
    let mut _version = None;
    let mut top_level_dir: Option<String> = None;
    let mut _entry_count = 0;

    let entries = archive.entries().map_err(IiError::IoError)?;

    for entry in entries {
        let entry = entry.map_err(IiError::IoError)?;
        let path = entry.path().map_err(IiError::IoError)?.to_path_buf();
        _entry_count += 1;

        // update top_level_dir logic
        if let Some(first_comp) = path.components().next() {
            let first_comp_str = first_comp.as_os_str().to_string_lossy().to_string();
            match &top_level_dir {
                None => top_level_dir = Some(first_comp_str),
                Some(current) => {
                    if current != &first_comp_str {
                        // Mixed top level entries, so no single top level dir
                        // But wait, files could be in top level. 
                        // If we have 'bin/' and 'lib/', top level dir is not helpful directly as a name
                        // unless it's like 'package-1.0/bin' and 'package-1.0/lib'
                        // If path starts with current, we are good.
                        if !path.starts_with(current) {
                             // This signals we don't have a single root directory like 'vscode/'
                             // But we might be in the root already.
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
        } else if file_name == "package.json" {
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
        
        // If we found a name, break?
        // We already break on desktop file found.
    }
    
    // Fallback: use top level dir if it looks like a package name
    if name.is_none() {
        if let Some(dir) = top_level_dir {
            // strip version numbers if possible? e.g. "code-1.2.3" -> "code"
            // Simple heuristic
            let clean_name = dir.split('-')
                .take_while(|part| !part.chars().next().unwrap_or('a').is_numeric())
                .collect::<Vec<&str>>()
                .join("-");
            
            if !clean_name.is_empty() {
                name = Some(clean_name);
            } else {
                 name = Some(dir);
            }
        }
    }

    Ok(PackageMetadata { name, version: _version })
}

fn parse_desktop_file_name(content: &str) -> Option<String> {
    for line in content.lines() {
        if line.trim().starts_with("Name=") {
            let raw_name = line.trim()["Name=".len()..].trim();
            // Slugify: lowercase, replace spaces with dashes, remove special chars
            let slug = raw_name.to_lowercase()
                .replace(' ', "-")
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            return Some(slug);
        }
    }
    None
}

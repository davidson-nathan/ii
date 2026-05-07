//! List command handler
//!
//! Lists all installed packages with optional filtering by source type,
//! package name, update status, and slots.

use crate::app::AppState;
use crate::backends::native::detect::PackageManager;
use crate::cli::output::Output;
use crate::core::errors::{IiError, Result};
use crate::core::history::History;
use crate::core::source::PackageSource;
use std::process::Command;

/// List installed packages
pub async fn cmd_list(
    app_state: &AppState,
    history: &History,
    type_filter: Option<&str>,
    name_filter: Option<&str>,
    updates_only: bool,
    show_slots: bool,
) -> Result<()> {
    let out = Output::new();
    let config = &app_state.config;

    // Parse the type filter if provided
    let source_filter = type_filter.map(parse_type_filter).transpose()?;

    // Get packages from ii database
    let mut ii_packages = history.list_packages()?;

    // Filter by source type if specified
    if let Some(source) = &source_filter {
        ii_packages.retain(|pkg| {
            pkg.source
                .parse::<PackageSource>()
                .map(|s| &s == source)
                .unwrap_or(false)
        });
    }

    // Filter by name if specified
    if let Some(name) = name_filter {
        let name_lower = name.to_lowercase();
        ii_packages.retain(|pkg| pkg.name.to_lowercase().contains(&name_lower));
    }

    // Filter to only show packages with updates if requested
    if updates_only {
        ii_packages.retain(|pkg| pkg.has_update());
    }

    // Get native packages if no filter or native filter is specified
    let mut native_packages = Vec::new();
    if source_filter.as_ref().map_or(true, |s| s.is_native()) {
        native_packages = get_native_packages(config)?;
    }

    // Display results
    out.header("Installed Packages");
    out.blank();

    if ii_packages.is_empty() && native_packages.is_empty() {
        out.print("No packages found matching the specified criteria.");
        return Ok(());
    }

    // Show ii-managed packages
    if !ii_packages.is_empty() {
        if show_slots {
            display_packages_with_slots(&out, &ii_packages);
        } else {
            display_packages(&out, &ii_packages);
        }
    }

    // Show native packages
    if !native_packages.is_empty() {
        if !ii_packages.is_empty() {
            out.blank();
            out.separator();
            out.blank();
        }
        display_native_packages(&out, &native_packages);
    }

    // Show summary
    out.blank();
    let total = ii_packages.len() + native_packages.len();
    out.print(format!("Total: {} package(s)", total));

    // Show breakdown by type for ii-managed packages
    if !ii_packages.is_empty() {
        use std::collections::HashMap;
        let mut type_counts: HashMap<String, usize> = HashMap::new();
        let mut update_counts: HashMap<String, usize> = HashMap::new();

        for pkg in &ii_packages {
            let type_label = get_type_label(&pkg.source).to_string();
            *type_counts.entry(type_label.clone()).or_insert(0) += 1;
            if pkg.has_update() {
                *update_counts.entry(type_label).or_insert(0) += 1;
            }
        }

        // Sort by type label
        let mut sorted_types: Vec<(String, usize)> = type_counts.into_iter().collect();
        sorted_types.sort_by(|a, b| a.0.cmp(&b.0));

        for (type_label, count) in sorted_types {
            let updates = update_counts.get(&type_label).unwrap_or(&0);
            if *updates > 0 {
                out.print(format!(
                    "  - {}: {} ({} updates available)",
                    type_label, count, updates
                ));
            } else {
                out.print(format!("  - {}: {}", type_label, count));
            }
        }
    }

    if !native_packages.is_empty() {
        out.print(format!("  - native: {}", native_packages.len()));
    }

    Ok(())
}

/// Parse type filter string (e.g., "git:", "tar:", "deb:")
fn parse_type_filter(filter: &str) -> Result<PackageSource> {
    let filter_lower = filter.to_lowercase();

    // Remove trailing colon if present
    let filter_type = filter_lower.strip_suffix(':').unwrap_or(&filter_lower);

    match filter_type {
        "git" | "github" | "gitlab" => Ok(PackageSource::GitHub), // GitHub as representative
        "tar" | "tarball" => Ok(PackageSource::Tar),
        "zst" => Ok(PackageSource::CrossZst),
        "deb" => Ok(PackageSource::CrossDeb),
        "rpm" => Ok(PackageSource::CrossRpm),
        "appi" | "appimage" => Ok(PackageSource::AppImage),
        "flatpak" => Ok(PackageSource::Flatpak),
        "native" | "sys" | "system" | "nat" => Ok(PackageSource::Native),
        "url" => Ok(PackageSource::Url),
        _ => Err(IiError::ValidationError(format!(
            "Unknown package source type: {}",
            filter
        ))),
    }
}

/// Display packages in standard format
fn display_packages(out: &Output, packages: &[crate::core::history::PackageInfo]) {
    use std::collections::HashMap;

    // Group packages by source type
    let mut grouped: HashMap<String, Vec<&crate::core::history::PackageInfo>> = HashMap::new();
    for pkg in packages {
        let type_label = get_type_label(&pkg.source).to_string();
        grouped.entry(type_label).or_default().push(pkg);
    }

    // Sort by type label
    let mut sorted_types: Vec<String> = grouped.keys().cloned().collect();
    sorted_types.sort();

    // Display each type group
    for type_label in sorted_types {
        let pkgs = grouped.get(&type_label).unwrap();

        out.subheader(format!("{}:", type_label));
        out.separator();
        out.blank();

        for pkg in pkgs {
            let slot = if pkg.slot == "default" {
                String::new()
            } else {
                format!("@{}", pkg.slot)
            };

            let update_indicator = if pkg.has_update() {
                format!(
                    " (update available: {} → {})",
                    pkg.version,
                    pkg.latest_available.as_deref().unwrap_or("unknown")
                )
            } else {
                String::new()
            };

            // Version already has 'v' prefix, don't add another one
            out.print(format!(
                "  {}{} {} [{}] from {}{}",
                pkg.name, slot, pkg.version, pkg.source, pkg.repo_name, update_indicator
            ));
        }

        out.blank();
    }
}

/// Get a short type label for a package source
fn get_type_label(source: &str) -> &'static str {
    match source {
        "git-github" | "git-gitlab" | "github" | "gitlab" => "git",
        "tar" => "tar",
        "cross-zst" => "zst",
        "cross-deb" | "Cross-DEB" => "deb",
        "cross-rpm" | "Cross-RPM" => "rpm",
        "appimage" => "appimage",
        "flatpak" => "flatpak",
        _ => "other",
    }
}

/// Display packages with slot information
fn display_packages_with_slots(out: &Output, packages: &[crate::core::history::PackageInfo]) {
    use std::collections::HashMap;

    // First group by type, then by name
    let mut by_type: HashMap<String, HashMap<String, Vec<&crate::core::history::PackageInfo>>> =
        HashMap::new();
    for pkg in packages {
        let type_label = get_type_label(&pkg.source);
        by_type
            .entry(type_label.to_string())
            .or_default()
            .entry(pkg.name.clone())
            .or_default()
            .push(pkg);
    }

    // Sort by type label
    let mut sorted_types: Vec<String> = by_type.keys().cloned().collect();
    sorted_types.sort();

    // Display each type group
    for type_label in sorted_types {
        let packages_by_name = by_type.get(&type_label).unwrap();

        out.subheader(format!("{} (with slots):", type_label));
        out.separator();
        out.blank();

        // Sort package names within this type
        let mut sorted_names: Vec<String> = packages_by_name.keys().cloned().collect();
        sorted_names.sort();

        // Display grouped packages
        for name in sorted_names {
            let pkgs = packages_by_name.get(&name).unwrap();

            if pkgs.len() == 1 {
                let pkg = &pkgs[0];
                let slot = if pkg.slot == "default" {
                    String::new()
                } else {
                    format!("@{}", pkg.slot)
                };

                let update_indicator = if pkg.has_update() {
                    format!(
                        " (↑ {})",
                        pkg.latest_available.as_deref().unwrap_or("unknown")
                    )
                } else {
                    String::new()
                };

                // Version already has 'v' prefix, don't add another one
                out.print(format!(
                    "  {}{} {} [{}]{}",
                    name, slot, pkg.version, pkg.source, update_indicator
                ));
            } else {
                out.print(format!("  {} ({} slots):", name, pkgs.len()));
                for pkg in pkgs {
                    let update_indicator = if pkg.has_update() { " ↑" } else { "" };
                    // Version already has 'v' prefix, don't add another one
                    out.print(format!(
                        "    - @{} {} [{}]{}",
                        pkg.slot, pkg.version, pkg.source, update_indicator
                    ));
                }
            }
        }

        out.blank();
    }
}

/// Display native packages
fn display_native_packages(out: &Output, packages: &[NativePackage]) {
    out.subheader("Native packages:");
    out.separator();
    out.blank();

    for pkg in packages.iter().take(50) {
        // Limit to first 50 packages to avoid overwhelming output
        out.print(format!("  {} - {}", pkg.name, pkg.version));
    }

    if packages.len() > 50 {
        out.print(format!("  ... and {} more", packages.len() - 50));
        out.blank();
        out.print("  (Showing first 50 native packages only)");
        out.print("   Use your native package manager directly for a full list:");
        out.print("   - Debian/Ubuntu: dpkg -l");
        out.print("   - Fedora/RHEL: dnf list installed");
        out.print("   - Arch: pacman -Q");
        out.print("   - openSUSE: zypper search --installed-only");
    }
}

/// Get list of native packages from system package manager
fn get_native_packages(_config: &crate::config::Config) -> Result<Vec<NativePackage>> {
    use crate::backends::native::detect::Distro;

    let distro = Distro::detect().unwrap_or(Distro::Arch); // Fallback to Arch
    let pm = distro.package_manager();
    let cmd = pm.list_command();

    tracing::debug!("Running native package list command: {:?}", cmd);

    let output = Command::new(&cmd[0])
        .args(&cmd[1..])
        .output()
        .map_err(|e| {
            crate::core::errors::IiError::Unknown(format!(
                "Failed to execute package manager command: {}",
                e
            ))
        })?;

    if !output.status.success() {
        tracing::warn!(
            "Native package list command failed: {:?}",
            String::from_utf8_lossy(&output.stderr)
        );
        return Ok(Vec::new());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let packages = parse_native_output(&stdout, &pm);

    Ok(packages)
}

/// Parse native package manager output
fn parse_native_output(output: &str, pm: &PackageManager) -> Vec<NativePackage> {
    let mut packages = Vec::new();

    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        match pm {
            PackageManager::Apt => {
                // Format: package\tversion\tarch
                let parts: Vec<&str> = line.split('\t').collect();
                if parts.len() >= 2 {
                    packages.push(NativePackage {
                        name: parts[0].to_string(),
                        version: parts[1].to_string(),
                    });
                }
            }
            PackageManager::Dnf | PackageManager::Zypper => {
                // Format: package\tversion\tarch
                let parts: Vec<&str> = line.split('\t').collect();
                if parts.len() >= 2 {
                    packages.push(NativePackage {
                        name: parts[0].to_string(),
                        version: parts[1].to_string(),
                    });
                }
            }
            PackageManager::Pacman => {
                // Format: package version
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    packages.push(NativePackage {
                        name: parts[0].to_string(),
                        version: parts[1..].join(" "),
                    });
                }
            }
            PackageManager::Apk => {
                // Format varies, try to parse package name and version
                if let Some(pos) = line.rfind('-') {
                    let name = line[..pos].to_string();
                    let version = line[pos + 1..].to_string();
                    packages.push(NativePackage { name, version });
                }
            }
        }
    }

    packages
}

/// Native package information
#[derive(Debug, Clone)]
struct NativePackage {
    name: String,
    version: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_type_label() {
        // Test tar packages (database format)
        assert_eq!(get_type_label("tar"), "tar");
        // Test cross-deb packages
        assert_eq!(get_type_label("cross-deb"), "deb");
        assert_eq!(get_type_label("Cross-DEB"), "deb");
        // Test cross-rpm packages
        assert_eq!(get_type_label("cross-rpm"), "rpm");
        assert_eq!(get_type_label("Cross-RPM"), "rpm");
        // Test git packages (both old and new formats)
        assert_eq!(get_type_label("git-github"), "git");
        assert_eq!(get_type_label("git-gitlab"), "git");
        assert_eq!(get_type_label("github"), "git");
        assert_eq!(get_type_label("gitlab"), "git");
        // Test other package types
        assert_eq!(get_type_label("appimage"), "appimage");
        assert_eq!(get_type_label("flatpak"), "flatpak");
        // Test unknown package types
        assert_eq!(get_type_label("unknown"), "other");
    }
}

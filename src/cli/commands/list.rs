//! List command handler
//!
//! Lists all installed packages with optional filtering by source type,
//! package name and slots.

use crate::app::AppState;
use crate::backends::native::detect::PackageManager;
use crate::cli::output::{CellColor, Column, Output, OutputStyle, Row, Table};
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
    show_slots: bool,
    json: bool,
) -> Result<()> {
    let out = Output::new();
    let config = &app_state.config;

    // Parse the type filter if provided
    let all_sources = type_filter == Some("all:");
    let source_filter = type_filter
        .filter(|_| !all_sources)
        .map(parse_type_filter)
        .transpose()?;

    // Get packages from ii database
    let mut ii_packages = history.list_packages()?;

    // Filter by source type if specified
    if let Some(sources) = &source_filter {
        ii_packages.retain(|pkg| {
            pkg.source
                .parse::<PackageSource>()
                .map(|s| sources.contains(&s))
                .unwrap_or(false)
        });
    }

    // Filter by name if specified
    if let Some(name) = name_filter {
        let name_lower = name.to_lowercase();
        ii_packages.retain(|pkg| pkg.name.to_lowercase().contains(&name_lower));
    }

    // The full system inventory is only queried when explicitly requested.
    // The default list contains packages recorded by ii.
    let mut native_packages = Vec::new();
    if all_sources || native_inventory_requested(source_filter.as_deref()) {
        // Native records in the database may also occur in the system inventory.
        ii_packages.retain(|pkg| {
            pkg.source
                .parse::<PackageSource>()
                .is_ok_and(|s| !s.is_native())
        });
        native_packages = get_native_packages(config)?;
        if let Some(name) = name_filter {
            let name = name.to_lowercase();
            native_packages.retain(|pkg| pkg.name.to_lowercase().contains(&name));
        }
    }

    if json {
        #[derive(serde::Serialize)]
        struct ListJson {
            schema_version: u32,
            packages: Vec<ListEntryJson>,
        }
        #[derive(serde::Serialize)]
        struct ListEntryJson {
            name: String,
            version: String,
            source: String,
            slot: String,
            install_path: Option<String>,
            has_update: bool,
            latest_available: Option<String>,
        }
        let mut packages: Vec<ListEntryJson> = ii_packages
            .iter()
            .map(|pkg| ListEntryJson {
                name: pkg.name.clone(),
                version: pkg.version.clone(),
                source: pkg.source.clone(),
                slot: pkg.slot.clone(),
                install_path: pkg.install_dir.clone(),
                has_update: pkg.has_update(),
                latest_available: pkg.latest_available.clone(),
            })
            .collect();
        for pkg in &native_packages {
            packages.push(ListEntryJson {
                name: pkg.name.clone(),
                version: pkg.version.clone(),
                source: "native".to_string(),
                slot: "default".to_string(),
                install_path: None,
                has_update: false,
                latest_available: None,
            });
        }
        let payload = ListJson {
            schema_version: 1,
            packages,
        };
        let mut json_out = Output::new();
        json_out.set_style(OutputStyle::Json);
        json_out.print(serde_json::to_string_pretty(&payload).map_err(IiError::JsonError)?);
        return Ok(());
    }

    // Display results
    out.header("Installed Packages");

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
    let total = ii_packages.len() + native_packages.len();
    out.print(format!("Total: {} package(s)", total));

    // Show breakdown by type for ii-managed packages
    if !ii_packages.is_empty() {
        use std::collections::HashMap;
        let mut type_counts: HashMap<String, usize> = HashMap::new();
        for pkg in &ii_packages {
            let type_label = get_type_label(&pkg.source).to_string();
            *type_counts.entry(type_label.clone()).or_insert(0) += 1;
        }

        // Sort by type label
        let mut sorted_types: Vec<(String, usize)> = type_counts.into_iter().collect();
        sorted_types.sort_by(|a, b| a.0.cmp(&b.0));

        for (type_label, count) in sorted_types {
            out.print(format!("  - {}: {}", type_label, count));
        }
    }

    if !native_packages.is_empty() {
        out.print(format!("  - native: {}", native_packages.len()));
    }

    Ok(())
}

fn native_inventory_requested(sources: Option<&[PackageSource]>) -> bool {
    sources.is_some_and(|sources| sources.iter().any(PackageSource::is_native))
}

/// Parse type filter string (e.g., "git:", "tar:", "deb:")
fn parse_type_filter(filter: &str) -> Result<Vec<PackageSource>> {
    use crate::core::source::{parse_source_selector, CanonicalSource, SourceSelector};
    let normalized;
    let filter = if filter.contains(':') {
        filter
    } else {
        normalized = format!("{filter}:");
        &normalized
    };
    let source = match parse_source_selector(filter) {
        Some(SourceSelector::SourceOnly(source)) => source,
        _ => {
            return Err(IiError::ValidationError(format!(
                "Unknown package source type: {}",
                filter
            )))
        }
    };
    Ok(vec![match source {
        CanonicalSource::Native => PackageSource::Native,
        CanonicalSource::Git => return Ok(vec![PackageSource::GitHub, PackageSource::GitLab]),
        CanonicalSource::GitHub => PackageSource::GitHub,
        CanonicalSource::GitLab => PackageSource::GitLab,
        CanonicalSource::CrossDeb => PackageSource::CrossDeb,
        CanonicalSource::CrossRpm => PackageSource::CrossRpm,
        CanonicalSource::CrossZst => PackageSource::CrossZst,
        CanonicalSource::Tar => PackageSource::Tar,
        CanonicalSource::AppImage => PackageSource::AppImage,
        CanonicalSource::Flatpak => PackageSource::Flatpak,
        CanonicalSource::Language => PackageSource::Language,
    }])
}

/// Display packages in standard format
fn display_packages(out: &Output, packages: &[crate::core::history::PackageInfo]) {
    display_managed_table(out, packages, false);
}

/// Get a short type label for a package source
fn get_type_label(source: &str) -> &'static str {
    match source {
        "git-github" | "git-gitlab" => "git",
        "tar" => "tar",
        "cross-zst" => "zst",
        "cross-deb" | "Cross-DEB" => "deb",
        "cross-rpm" | "Cross-RPM" => "rpm",
        "appimage" => "appimage",
        "flatpak" => "flatpak",
        "language" => "lang",
        _ => "other",
    }
}

/// Display packages with slot information
fn display_packages_with_slots(out: &Output, packages: &[crate::core::history::PackageInfo]) {
    display_managed_table(out, packages, true);
}

fn display_managed_table(
    out: &Output,
    packages: &[crate::core::history::PackageInfo],
    show_slots: bool,
) {
    if out.style() == OutputStyle::Compact {
        for pkg in packages {
            let slot = if pkg.slot == "default" && !show_slots {
                "".to_string()
            } else {
                format!("@{}", pkg.slot)
            };
            out.print(format!(
                "{}{} {} {}",
                pkg.name,
                slot,
                pkg.version,
                get_type_label(&pkg.source)
            ));
        }
        return;
    }

    out.subheader("ii-managed packages");
    let mut table = Table::new()
        .column(Column::new("Package", 22).color(CellColor::Cyan))
        .column(Column::new("Slot", 12))
        .column(Column::new("Version", 16))
        .column(Column::new("Source", 12))
        .column(Column::new("Repository", 18));
    for pkg in packages {
        let slot = if pkg.slot == "default" && !show_slots {
            "-"
        } else {
            pkg.slot.as_str()
        };
        table = table.add_row(
            Row::new()
                .cell(pkg.name.as_str())
                .cell(slot)
                .cell(pkg.version.as_str())
                .cell(get_type_label(&pkg.source))
                .cell(pkg.repo_name.as_str()),
        );
    }
    out.table(&table);
}

/// Display native packages
fn display_native_packages(out: &Output, packages: &[NativePackage]) {
    out.subheader("Native packages:");
    if out.style() == OutputStyle::Compact {
        for pkg in packages.iter() {
            out.print(format!("{} {} native", pkg.name, pkg.version));
        }
    } else {
        let mut table = Table::new()
            .column(Column::new("Package", 28).color(CellColor::Cyan))
            .column(Column::new("Version", 24))
            .column(Column::new("Source", 12));
        for pkg in packages.iter() {
            table = table.add_row(
                Row::new()
                    .cell(pkg.name.as_str())
                    .cell(pkg.version.as_str())
                    .cell("native"),
            );
        }
        out.table(&table);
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
        return Err(crate::core::errors::IiError::OperationFailed {
            operation: "List native packages".into(),
            target: cmd.join(" "),
            detail: format!(
                "{}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        });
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
    fn native_inventory_requires_explicit_selection() {
        assert!(!native_inventory_requested(None));
        assert!(!native_inventory_requested(Some(&[PackageSource::Tar])));
        assert!(native_inventory_requested(Some(&[PackageSource::Native])));
    }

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
        // Test git packages
        assert_eq!(get_type_label("git-github"), "git");
        assert_eq!(get_type_label("git-gitlab"), "git");
        // Test other package types
        assert_eq!(get_type_label("appimage"), "appimage");
        assert_eq!(get_type_label("flatpak"), "flatpak");
        // Test unknown package types
        assert_eq!(get_type_label("unknown"), "other");
    }
}

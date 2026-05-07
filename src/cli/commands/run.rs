//! Run command - Execute installed packages

use crate::app::AppState;
use crate::cli::output::Output;
use crate::core::dal::{PackageBinaryRepository, PackageRepository};
use crate::core::errors::{IiError, Result};
use std::process::Command;

/// Parse package name and optional slot from input
/// Supports: "package" -> (package, None), "package@slot" -> (package, Some(slot))
pub fn parse_package_slot(input: &str) -> (String, Option<String>) {
    if let Some((name, slot)) = input.split_once('@') {
        (name.to_string(), Some(slot.to_string()))
    } else {
        (input.to_string(), None)
    }
}

/// Run an installed package
pub async fn run(
    app: &AppState,
    package: &str,
    slot: Option<&str>,
    background: bool,
) -> Result<()> {
    // Parse package@slot syntax if present in package name
    let (package_name, parsed_slot) = parse_package_slot(package);

    // Use parsed slot if no explicit slot provided
    let slot_name = slot.or(parsed_slot.as_deref()).unwrap_or("default");

    // Find the binary using the new schema
    let db = app.db();
    let pkg_repo = PackageRepository::new(&db);
    let binary_repo = PackageBinaryRepository::new(&db);

    // Try to find the package
    let package = pkg_repo
        .get_by_identity(&package_name, "git-github", "git-github", slot_name)
        .or(pkg_repo.get_by_identity(&package_name, "git-gitlab", "git-gitlab", slot_name))
        .or(pkg_repo.get_by_identity(&package_name, "tar", "local-tar", slot_name))
        .or(pkg_repo.get_by_identity(&package_name, "url", "local-url", slot_name))
        .ok()
        .flatten();

    let binary_path = match package {
        Some(pkg) => {
            // Get binaries for this package
            let binaries = binary_repo.list_by_package_id(pkg.id).ok();
            binaries.and_then(|bins| {
                bins.into_iter()
                    .find(|b| b.is_primary)
                    .map(|b| b.symlink_path)
            })
        }
        None => None,
    };

    match binary_path {
        Some(path) => {
            let out = Output::new();
            out.section_header(&format!("Running {}...", package_name));

            // Execute the binary
            let result = Command::new(&path).spawn();

            match result {
                Ok(mut child) => {
                    if background {
                        out.success(format!(
                            "{} started in background (PID: {})",
                            package_name,
                            child.id()
                        ));
                    } else {
                        child.wait().map_err(IiError::from)?;
                    }
                    Ok(())
                }
                Err(e) => Err(IiError::IoError(e)),
            }
        }
        None => {
            // Check if package exists at all
            let exists = pkg_repo
                .get_by_identity(&package_name, "git-github", "git-github", slot_name)
                .or(pkg_repo.get_by_identity(&package_name, "git-gitlab", "git-gitlab", slot_name))
                .or(pkg_repo.get_by_identity(&package_name, "tar", "local-tar", slot_name))
                .or(pkg_repo.get_by_identity(&package_name, "url", "local-url", slot_name))
                .ok()
                .flatten()
                .is_some();

            if exists {
                Err(IiError::PackageOperationFailed(format!(
                    "No launcher for {}@{}",
                    package_name, slot_name
                )))
            } else {
                Err(IiError::PackageNotInstalled(format!(
                    "{}@{}",
                    package_name, slot_name
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_package_slot_no_slot() {
        assert_eq!(
            parse_package_slot("firefox"),
            (String::from("firefox"), None)
        );
    }

    #[test]
    fn test_parse_package_slot_with_slot() {
        assert_eq!(
            parse_package_slot("firefox@nightly"),
            (String::from("firefox"), Some(String::from("nightly")))
        );
    }

    #[test]
    fn test_parse_package_slot_multiple_at() {
        // Should split on first @ only
        assert_eq!(
            parse_package_slot("firefox@nightly@extra"),
            (String::from("firefox"), Some(String::from("nightly@extra")))
        );
    }
}

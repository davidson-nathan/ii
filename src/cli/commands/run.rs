//! Run command - Execute installed packages

use crate::app::AppState;
use crate::cli::output::Output;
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

    // Find the binary
    let db = app.db();
    let binary_path: Option<String> = db
        .query_row(
            "SELECT launcher_path FROM installed_packages WHERE name = ? AND slot = ?",
            [&package_name, slot_name],
            |row| row.get(0),
        )
        .ok()
        .filter(|path: &String| !path.trim().is_empty())
        .or_else(|| {
            // Compatibility fallback for legacy git installs that only populated git_packages.
            db.query_row(
                "SELECT binary_path
                 FROM git_packages
                 WHERE name = ? AND slot = ? AND source_type IN ('git-github', 'git-gitlab')
                 ORDER BY id DESC
                 LIMIT 1",
                [&package_name, slot_name],
                |row| row.get::<_, String>(0),
            )
            .ok()
            .filter(|path: &String| !path.trim().is_empty())
        });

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
            let exists_in_installed: bool = db
                .query_row(
                    "SELECT COUNT(*) > 0 FROM installed_packages WHERE name = ?",
                    [&package_name],
                    |row| row.get(0),
                )
                .unwrap_or(false);
            let exists_in_git: bool = db
                .query_row(
                    "SELECT COUNT(*) > 0
                     FROM git_packages
                     WHERE name = ? AND source_type IN ('git-github', 'git-gitlab')",
                    [&package_name],
                    |row| row.get(0),
                )
                .unwrap_or(false);
            let exists = exists_in_installed || exists_in_git;

            if exists {
                Err(IiError::PackageOperationFailed(format!(
                    "No launcher for {}",
                    package_name
                )))
            } else {
                Err(IiError::PackageNotInstalled(package_name))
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

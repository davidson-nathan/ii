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
    let (package, source) = match package.split_once(':') {
        Some(("github", name)) => (name, Some("git-github")),
        Some(("gitlab", name)) => (name, Some("git-gitlab")),
        _ => (package, None),
    };
    let (package_name, parsed_slot) = parse_package_slot(package);

    // Use parsed slot if no explicit slot provided
    let slot_name = slot.or(parsed_slot.as_deref()).unwrap_or("default");

    // Find the binary using the new schema
    let db = app.db();
    let pkg_repo = PackageRepository::new(&db);
    let binary_repo = PackageBinaryRepository::new(&db);

    let identities = [
        ("git-github", "git-github"),
        ("git-gitlab", "git-gitlab"),
        ("tar", "local-tar"),
        ("url", "local-url"),
    ];
    let mut package = None;
    for (source_type, source_name) in identities {
        if source.is_some_and(|requested| requested != source_type) {
            continue;
        }
        if let Some(found) =
            pkg_repo.get_by_identity(&package_name, source_type, source_name, slot_name)?
        {
            package = Some(found);
            break;
        }
    }
    let exists = package.is_some();
    let binary_path = match package {
        Some(pkg) => binary_repo.get_primary_binary_path(pkg.id)?,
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
                        let status = child.wait().map_err(IiError::from)?;
                        if !status.success() {
                            return Err(IiError::ProgramFailed {
                                program: path.clone(),
                                status: status.to_string(),
                            });
                        }
                    }
                    Ok(())
                }
                Err(e) => Err(IiError::IoError(e)),
            }
        }
        None => {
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

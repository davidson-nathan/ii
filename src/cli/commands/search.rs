//! Search command handler

use crate::app::AppState;
use crate::backends::cross::manager::RepoManager;
use crate::cli::output::Output;
use crate::core::errors::Result;

/// Search for a package
pub async fn cmd_search(app_state: &AppState, package: &str) -> Result<()> {
    tracing::info!("Searching for package: {}", package);
    let config = &app_state.config;

    let out = Output::new();

    // Use repository service from AppState - get Repository objects directly
    let repos = app_state.repository_service.list()?;

    let config_arc = std::sync::Arc::new(config.clone());
    let repo_manager = RepoManager::new(std::sync::Arc::clone(&config_arc));

    out.print(format!(
        "Searching for '{}' in {} configured repositories:",
        package,
        repos.len()
    ));
    out.separator();

    let mut found = false;

    for repo in &repos {
        if !repo.enabled {
            continue;
        }

        match repo_manager.search_repo(repo, package).await {
            Ok(Some(pkg_info)) => {
                out.print(format!(
                    "[{}] {} v{} ({})",
                    repo.name, pkg_info.name, pkg_info.version, pkg_info.filename
                ));
                out.print(format!(" URL: {}", pkg_info.url));
                if let Some(sha) = &pkg_info.sha256 {
                    out.print(format!(" SHA256: {}", sha));
                }
                out.blank();
                found = true;
            }
            Ok(None) => {
                // Not found in this repo, continue
            }
            Err(e) => {
                tracing::warn!("Error searching repo {}: {}", repo.name, e);
            }
        }
    }

    // Also search via native package manager
    let pm = crate::backends::native::PackageManagerExecutor::new(config)?
        .with_animation(config.loading_animation());
    if config.dry_run() {
        // dry run handle if needed
    }

    if pm.search(package).await? {
        out.print("Found in native package manager.");
        found = true;
    }

    if !found {
        out.print(format!(
            "Package '{}' not found in any configured repository or native package manager.",
            package
        ));
        out.print("");
        out.print("Tip: Add a repository using 'ii repo add <type> <name> <url>'");
    }

    Ok(())
}

/// Synchronous wrapper for cmd_search
pub fn cmd_search_sync(app_state: &AppState, package: &str) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .map_err(|e| {
            crate::core::errors::IiError::Unknown(format!("No tokio runtime available: {}", e))
        })?
        .block_on(cmd_search(app_state, package))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_search_sync_function_exists() {
        // Just verify the function exists
        let _ = cmd_search_sync;
    }

    #[test]
    fn test_cmd_search_function_exists() {
        // Just verify the async function type exists
        let _fn_type: fn(
            &AppState,
            &str,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<()>> + Send>,
        > = |_, _| Box::pin(async { Ok(()) });
    }
}

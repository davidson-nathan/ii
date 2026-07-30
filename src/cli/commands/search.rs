//! Search command handler

use crate::app::workflow::search::{repo_type_to_package_type, SearchOutput, SearchResultEntry};
use crate::app::AppState;
use crate::backends::cross::manager::RepoManager;
use crate::cli::output::{Output, OutputStyle};
use crate::core::errors::{IiError, Result};

/// Search for a package
pub async fn cmd_search(
    app_state: &AppState,
    package: &str,
    repo_only: bool,
    json: bool,
) -> Result<()> {
    tracing::info!("Searching for package: {}", package);
    let config = &app_state.config;
    let output = SearchOutput::new();
    let out = Output::new();

    // Use repository service from AppState - get Repository objects directly
    let repos = app_state.repository_service.list()?;

    let config_arc = std::sync::Arc::new(config.clone());
    let repo_manager = RepoManager::new(std::sync::Arc::clone(&config_arc));
    let mut results = Vec::new();

    for repo in &repos {
        if !repo.enabled {
            continue;
        }

        match repo_manager.search_repo(repo, package).await {
            Ok(Some(pkg_info)) => {
                let mut description = format!("asset: {}", pkg_info.filename);
                if let Some(sha) = &pkg_info.sha256 {
                    description = format!("{} | sha256: {}", description, sha);
                }
                let pkg_type = repo_type_to_package_type(&repo.repo_type).to_string();
                results.push(SearchResultEntry {
                    source: repo.name.clone(),
                    package_type: pkg_type,
                    package: pkg_info.name,
                    version: pkg_info.version,
                    description,
                    exact_match: true,
                    installed: false,
                });
            }
            Ok(None) => {
                // Not found in this repo, continue
            }
            Err(e) => {
                tracing::warn!("Error searching repo {}: {}", repo.name, e);
            }
        }
    }

    // Also search via native package manager unless --repo was requested
    if !repo_only {
        let pm = crate::backends::native::PackageManagerExecutor::new(config)?
            .with_animation(config.loading_animation());

        if pm.search(package).await? {
            results.push(SearchResultEntry {
                source: "native".to_string(),
                package_type: "native".to_string(),
                package: package.to_string(),
                version: "available".to_string(),
                description: "Found in native package manager index".to_string(),
                exact_match: true,
                installed: false,
            });
        }
    }

    if json {
        #[derive(serde::Serialize)]
        struct SearchJson {
            schema_version: u32,
            query: String,
            results: Vec<SearchEntryJson>,
        }
        #[derive(serde::Serialize)]
        struct SearchEntryJson {
            source: String,
            package_type: String,
            package: String,
            version: String,
            description: String,
            exact_match: bool,
            installed: bool,
        }
        let payload = SearchJson {
            schema_version: 1,
            query: package.to_string(),
            results: results
                .iter()
                .map(|r| SearchEntryJson {
                    source: r.source.clone(),
                    package_type: r.package_type.clone(),
                    package: r.package.clone(),
                    version: r.version.clone(),
                    description: r.description.clone(),
                    exact_match: r.exact_match,
                    installed: r.installed,
                })
                .collect(),
        };
        let mut json_out = Output::new();
        json_out.set_style(OutputStyle::Json);
        json_out.print(serde_json::to_string_pretty(&payload).map_err(IiError::JsonError)?);
        return Ok(());
    }

    output.show_results(package, &results);
    output.show_summary(package, results.len());

    if results.is_empty() {
        out.blank();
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
        .block_on(cmd_search(app_state, package, false, false))
}

#[cfg(test)]
mod tests {}

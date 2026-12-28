//! Search command handler

use crate::app::workflow::search::{repo_type_to_package_type, SearchOutput, SearchResultEntry};
use crate::app::AppState;
use crate::backends::cross::manager::RepoManager;
use crate::cli::output::{Output, OutputStyle};
use crate::core::errors::{IiError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SearchScope {
    Managed,
    Native,
    All,
}

fn search_scope(package: &str, repo_only: bool, all: bool) -> Result<(&str, SearchScope)> {
    use crate::core::source::{parse_source_selector, CanonicalSource, SourceSelector};
    let (query, selected) = if let Some(query) = package.strip_prefix("all:") {
        (query, Some(SearchScope::All))
    } else {
        match parse_source_selector(package) {
            Some(SourceSelector::Package {
                source: CanonicalSource::Native,
                name: _,
            }) => (
                package.split_once(':').unwrap().1,
                Some(SearchScope::Native),
            ),
            Some(SourceSelector::SourceOnly(_)) => {
                return Err(IiError::ValidationError(
                    "Search source selector requires a query".into(),
                ))
            }
            Some(SourceSelector::Package { .. }) => {
                return Err(IiError::ValidationError(
                    "Search supports sys: and all: source selectors".into(),
                ))
            }
            None => (package, None),
        }
    };
    if query.is_empty() || query.starts_with('-') {
        return Err(IiError::ValidationError(
            "Search requires a package query".into(),
        ));
    }
    if (repo_only && (all || selected.is_some_and(|scope| scope != SearchScope::Managed)))
        || (all && selected == Some(SearchScope::Native))
    {
        return Err(IiError::ValidationError(
            "Conflicting search source selectors".into(),
        ));
    }
    Ok((
        query,
        selected.unwrap_or(if all {
            SearchScope::All
        } else {
            SearchScope::Managed
        }),
    ))
}

/// Search for a package
pub async fn cmd_search(
    app_state: &AppState,
    package: &str,
    repo_only: bool,
    all: bool,
    json: bool,
) -> Result<()> {
    let (package, scope) = search_scope(package, repo_only, all)?;
    tracing::info!("Searching for package: {}", package);
    let config = &app_state.config;
    let output = SearchOutput::new();
    let out = Output::new();

    // Use repository service from AppState - get Repository objects directly
    let repos = if scope == SearchScope::Native {
        Vec::new()
    } else {
        app_state.repository_service.list()?
    };

    let config_arc = std::sync::Arc::new(config.clone());
    let repo_manager = RepoManager::new(std::sync::Arc::clone(&config_arc));
    let mut results = Vec::new();
    let mut failures = Vec::new();
    let total = repos.iter().filter(|repo| repo.enabled).count();

    for (index, repo) in repos.iter().filter(|repo| repo.enabled).enumerate() {
        if !json {
            out.info(format!(
                "Searching repository {}/{}: {}",
                index + 1,
                total,
                repo.name
            ));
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
                failures.push(format!("{}: {e}", repo.name));
            }
        }
    }

    if matches!(scope, SearchScope::Native | SearchScope::All) {
        let native_result = match crate::backends::native::PackageManagerExecutor::new(config) {
            Ok(pm) => {
                pm.with_animation(config.loading_animation())
                    .search(package)
                    .await
            }
            Err(error) => Err(error),
        };
        let found = match native_result {
            Ok(found) => found,
            Err(error) => {
                failures.push(format!("native: {error}"));
                false
            }
        };
        if found {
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
            failures: Vec<String>,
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
            failures: failures.clone(),
        };
        let mut json_out = Output::new();
        json_out.set_style(OutputStyle::Json);
        json_out.print(serde_json::to_string_pretty(&payload).map_err(IiError::JsonError)?);
        return search_result(package, failures);
    }

    if !results.is_empty() || failures.is_empty() {
        output.show_results(package, &results);
        output.show_summary(package, results.len());
    } else {
        out.info("Search incomplete. No results were returned by the available sources.");
    }
    for failure in &failures {
        out.warning(format!("Search failed for {failure}"));
    }

    if results.is_empty() && failures.is_empty() {
        out.blank();
        out.print("Tip: Add a repository using 'ii repo add <type> <name> <url>'");
    }

    search_result(package, failures)
}

fn search_result(package: &str, failures: Vec<String>) -> Result<()> {
    if failures.is_empty() {
        Ok(())
    } else {
        Err(IiError::OperationFailed {
            operation: "Search".into(),
            target: package.into(),
            detail: failures.join("\n"),
        })
    }
}

/// Synchronous wrapper for cmd_search
pub fn cmd_search_sync(app_state: &AppState, package: &str) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .map_err(|e| {
            crate::core::errors::IiError::Unknown(format!("No tokio runtime available: {}", e))
        })?
        .block_on(cmd_search(app_state, package, false, false, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_scopes_are_explicit_and_equivalent() {
        assert_eq!(
            search_scope("firefox", false, false).unwrap(),
            ("firefox", SearchScope::Managed)
        );
        assert_eq!(
            search_scope("sys:firefox", false, false).unwrap(),
            ("firefox", SearchScope::Native)
        );
        assert_eq!(
            search_scope("all:firefox", false, false).unwrap(),
            search_scope("firefox", false, true).unwrap()
        );
        assert!(search_scope("sys:firefox", false, true).is_err());
        assert!(search_scope("all:firefox", true, false).is_err());
        assert!(search_scope("sys:", false, false).is_err());
    }

    #[test]
    fn partial_search_failure_is_reported() {
        assert!(search_result("go", vec![]).is_ok());
        let error = search_result("go", vec!["repo: timeout".into()]).unwrap_err();
        assert_eq!(error.exit_code(), 1);
        assert!(error.to_string().contains("repo: timeout"));
    }
}

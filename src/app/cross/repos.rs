//! Cross-distro repository management
//!
//! This module provides functions for managing cross-distro repositories,
//! including adding, removing, and listing repositories.

use crate::cli::output::Output;
use crate::config::{Config, RepoType};
use crate::core::errors::{IiError, Result};
use crate::core::repository_service::RepositoryService;

/// Add a cross-distro repository
///
/// # Arguments
/// * `config` - The configuration
/// * `repository_service` - The repository service
/// * `name` - Repository name
/// * `url` - Repository URL
/// * `repo_type` - Repository type (deb, rpm, tarball)
/// * `extra_options` - Additional options specific to repository type
pub fn add_cross_repo(
    _config: &Config,
    repository_service: &RepositoryService,
    name: &str,
    url: &str,
    repo_type: &str,
    extra_options: &[String],
) -> Result<()> {
    let repo_type = parse_repo_type(repo_type, extra_options)?;

    let repo_type_str = match &repo_type {
        RepoType::Deb { .. } => "deb",
        RepoType::Rpm { .. } => "rpm",
        RepoType::Tarball { .. } => "tarball",
        RepoType::Zst { .. } => "zst",
    };

    repository_service.upsert(
        name,
        url,
        repo_type_str,
        0,    // priority
        None, // config_path
    )?;

    let out = Output::new();
    out.success(format!(
        "Added repository '{}' (type: {:?})",
        name, repo_type
    ));

    Ok(())
}

/// Remove a cross-distro repository
///
/// # Arguments
/// * `config` - The configuration
/// * `repository_service` - The repository service
/// * `name` - Repository name
pub fn remove_cross_repo(
    _config: &Config,
    repository_service: &RepositoryService,
    name: &str,
) -> Result<()> {
    let repos = repository_service.list()?;

    let _repo = repos
        .iter()
        .find(|r| r.name == name)
        .ok_or_else(|| IiError::RepoNotFound(name.to_string()))?;

    repository_service.remove(name)?;

    let out = Output::new();
    out.success(format!("Removed repository '{}'", name));

    Ok(())
}

/// List all cross-distro repositories
///
/// # Arguments
/// * `config` - The configuration
/// * `repository_service` - The repository service
pub fn list_cross_repos(_config: &Config, repository_service: &RepositoryService) -> Result<()> {
    let repos = repository_service.list()?;

    let out = Output::new();

    if repos.is_empty() {
        out.print("No repositories configured.");
        out.print("Add a repository with: ii repo add <type> <name> <url>");
        return Ok(());
    }

    out.section_header(&format!("Configured Repositories ({})", repos.len()));

    for repo in &repos {
        let status = if repo.enabled { "enabled" } else { "disabled" };
        out.print(format!(
            "[{}] {} - {} ({})",
            repo.repo_type, repo.name, repo.url, status
        ));
    }

    Ok(())
}

/// Enable a cross-distro repository
///
/// # Arguments
/// * `config` - The configuration
/// * `repository_service` - The repository service
/// * `name` - Repository name
pub fn enable_cross_repo(
    _config: &Config,
    repository_service: &RepositoryService,
    name: &str,
) -> Result<()> {
    let repos = repository_service.list()?;

    let repo = repos
        .iter()
        .find(|r| r.name == name)
        .ok_or_else(|| IiError::RepoNotFound(name.to_string()))?;

    if repo.enabled {
        let out = Output::new();
        out.print(format!("Repository '{}' is already enabled", name));
        return Ok(());
    }

    repository_service.enable(name)?;

    let out = Output::new();
    out.success(format!("Enabled repository '{}'", name));

    Ok(())
}

/// Disable a cross-distro repository
///
/// # Arguments
/// * `config` - The configuration
/// * `repository_service` - The repository service
/// * `name` - Repository name
pub fn disable_cross_repo(
    _config: &Config,
    repository_service: &RepositoryService,
    name: &str,
) -> Result<()> {
    let repos = repository_service.list()?;

    let repo = repos
        .iter()
        .find(|r| r.name == name)
        .ok_or_else(|| IiError::RepoNotFound(name.to_string()))?;

    if !repo.enabled {
        let out = Output::new();
        out.print(format!("Repository '{}' is already disabled", name));
        return Ok(());
    }

    repository_service.disable(name)?;

    let out = Output::new();
    out.success(format!("Disabled repository '{}'", name));

    Ok(())
}

/// Parse repository type from string and extra options
fn parse_repo_type(repo_type: &str, extra_options: &[String]) -> Result<RepoType> {
    match repo_type.to_lowercase().as_str() {
        "deb" => {
            let dist = extra_options
                .first()
                .cloned()
                .unwrap_or_else(|| "stable".to_string());
            let component = extra_options
                .get(1)
                .cloned()
                .unwrap_or_else(|| "main".to_string());
            let key_url = extra_options.get(2).cloned();
            Ok(RepoType::Deb {
                dist,
                component,
                key_url,
            })
        }
        "rpm" => {
            let key_url = extra_options.first().cloned();
            Ok(RepoType::Rpm { key_url })
        }
        "tar" | "tarball" => {
            let archive_type = extra_options
                .first()
                .cloned()
                .unwrap_or_else(|| "tar.gz".to_string());
            let install_path = extra_options
                .get(1)
                .cloned()
                .unwrap_or_else(|| "/opt/ii/apps".to_string());
            Ok(RepoType::Tarball {
                archive_type,
                install_path,
            })
        }
        "zst" | "zstd" => {
            let arch = extra_options
                .first()
                .cloned()
                .unwrap_or_else(|| "x86_64".to_string());
            Ok(RepoType::Zst { arch })
        }
        _ => Err(IiError::InvalidOperation(format!(
            "Unknown repository type: {}",
            repo_type
        ))),
    }
}

use crate::app::updater::UpdateInfo;
use crate::backends::cross::manager::PackageInfo;
use crate::backends::cross::RepoManager;
use crate::config::{Config, RepoConfig, RepoType};
use crate::core::errors::{IiError, Result};
use crate::core::history::History;

/// Install cross-distro packages from configured repositories.
pub async fn install_cross_packages(
    config: &Config,
    history: &mut History,
    packages: &[String],
) -> Result<()> {
    tracing::info!("Installing cross-distro packages: {:?}", packages);

    let repo_manager = RepoManager::new(config.clone());
    let repos = config.list_repos()?;

    if repos.is_empty() {
        println!("No repositories configured.");
        println!("Add a repository with: ii repo add <type> <name> <url>");
        return Ok(());
    }

    let mut failed_packages: Vec<(String, String)> = Vec::new();

    for package_spec in packages {
        let (repo_type_filter, package_name) = parse_package_spec(package_spec)?;

        println!(
            "Searching for '{}' in {} repositories...",
            package_name,
            if let Some(ref filter) = repo_type_filter {
                filter.as_str()
            } else {
                "all"
            }
        );

        match find_package_in_repos(&repo_manager, &repos, &package_name, repo_type_filter.as_deref()).await {
            Ok((repo, pkg_info)) => {
                println!(
                    "Found {} in repository [{}] (version: {})",
                    package_name, repo.name, pkg_info.version
                );

                match install_cross_package(config, &repo, &pkg_info).await {
                    Ok(final_info) => {
                        history.record_cross_package(
                            &final_info.name,
                            &final_info.version,
                            &repo.name,
                            repo_type_for_history(&repo.repo_type),
                        )?;
                        println!(
                            "Successfully installed '{}' from repository '{}'.",
                            final_info.name, repo.name
                        );
                    }
                    Err(e) => {
                        tracing::error!("Failed to install package {}: {}", package_name, e);
                        failed_packages.push((package_spec.clone(), e.to_string()));
                    }
                }
            }
            Err(e) => {
                tracing::error!("Failed to find package {}: {}", package_name, e);
                failed_packages.push((package_spec.clone(), "not found in repositories".to_string()));
            }
        }
    }

    if !failed_packages.is_empty() {
        let error_msg = failed_packages
            .iter()
            .map(|(pkg, msg)| format!("{} ({})", pkg, msg))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(IiError::PackageNotFoundInRepo(
            failed_packages[0].0.clone(),
            error_msg,
        ));
    }

    Ok(())
}

/// Parse package specification to extract optional prefix and package name.
///
/// Returns `(optional_repo_type_filter, package_name)`.
fn parse_package_spec(spec: &str) -> Result<(Option<String>, String)> {
    if let Some(rest) = spec.strip_prefix("rpm:") {
        Ok((Some("rpm".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("deb:") {
        Ok((Some("deb".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("tar:") {
        Ok((Some("tar".to_string()), rest.to_string()))
    } else {
        Ok((None, spec.to_string()))
    }
}

/// Find a package in repositories, optionally filtering by repository type.
async fn find_package_in_repos(
    repo_manager: &RepoManager,
    repos: &[RepoConfig],
    package: &str,
    repo_type_filter: Option<&str>,
) -> Result<(RepoConfig, PackageInfo)> {
    let mut errors: Vec<(String, IiError)> = Vec::new();

    for repo in repos {
        if !repo.enabled {
            continue;
        }

        if let Some(filter) = repo_type_filter {
            let repo_type_str = match &repo.repo_type {
                RepoType::Deb { .. } => "deb",
                RepoType::Rpm { .. } => "rpm",
                RepoType::Tarball { .. } => "tar",
            };
            if repo_type_str != filter {
                continue;
            }
        }

        match repo_manager.search_repo(repo, package).await {
            Ok(Some(pkg_info)) => return Ok((repo.clone(), pkg_info)),
            Err(e) => {
                tracing::warn!("Error searching repo {}: {}", repo.name, e);
                errors.push((repo.name.clone(), e));
            }
            Ok(None) => continue,
        }
    }

    let error_msg = if errors.is_empty() {
        let filter_msg = repo_type_filter
            .map(|f| format!(" {} repositories", f))
            .unwrap_or_default();
        format!("Package '{}' not found in{}.", package, filter_msg)
    } else {
        let error_details: Vec<String> = errors
            .iter()
            .map(|(repo, err)| format!("{}: {}", repo, err))
            .collect();
        format!(
            "Package '{}' not found. Errors encountered during search:\n{}",
            package,
            error_details.join("\n")
        )
    };

    Err(IiError::PackageNotFoundInRepo(package.to_string(), error_msg))
}

/// Install a single cross-distro package.
async fn install_cross_package(
    config: &Config,
    repo: &RepoConfig,
    pkg_info: &PackageInfo,
) -> Result<PackageInfo> {
    let download_path = config.cache_dir.join(&pkg_info.filename);

    if download_path.exists() {
        println!("Package found in cache: {}", download_path.display());
    } else if crate::security::Security::is_root() {
        let temp_dir = tempfile::TempDir::new().map_err(IiError::IoError)?;
        let temp_file = temp_dir.path().join(&pkg_info.filename);

        crate::worker::Worker::spawn_download(
            &pkg_info.url,
            &temp_file,
            None,
            &config.worker_user,
            temp_dir.path(),
        )?;

        std::fs::rename(&temp_file, &download_path).map_err(IiError::IoError)?;
        println!("Downloaded via worker to: {}", download_path.display());
    } else {
        let mut downloader =
            crate::infra::download::Downloader::new().with_rate_limiter(config.rate_limiter.clone());
        downloader.download(&pkg_info.url, &download_path).await?;
        println!("Downloaded to: {}", download_path.display());
    }

    let mut final_pkg_info = pkg_info.clone();
    if matches!(repo.repo_type, RepoType::Tarball { .. }) {
        tracing::info!("Inspecting tarball for metadata...");
        match crate::infra::archive::inspect_tarball(&download_path) {
            Ok(metadata) => {
                if let Some(name) = metadata.name {
                    tracing::info!("Inferred package name from tarball: {}", name);
                    final_pkg_info.name = name;
                }
            }
            Err(e) => {
                tracing::warn!("Failed to inspect tarball: {}", e);
            }
        }
    }

    let build_dir = config.build_root.join(format!("ii-cross-{}", final_pkg_info.name));
    std::fs::create_dir_all(&build_dir)?;

    let update_info = UpdateInfo {
        name: final_pkg_info.name.clone(),
        current_version: final_pkg_info.version.clone(),
        latest_version: final_pkg_info.version.clone(),
        repo_name: repo.name.clone(),
        repo_type: repo_type_for_history(&repo.repo_type).to_string(),
        package_info: final_pkg_info.clone(),
    };

    let pkgbuild_content = generate_pkgbuild_for_cross(config, &final_pkg_info, &update_info)?;
    std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

    let existing_pkg = std::fs::read_dir(&build_dir)?
        .filter_map(|r| r.ok())
        .find(|entry| {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.ends_with(".pkg.tar") || name.ends_with(".pkg.tar.zst")
        });

    let built_pkg = if let Some(entry) = existing_pkg {
        println!("Using existing built package: {}", entry.path().display());
        entry.path()
    } else {
        println!("Building package...");
        crate::builder::MakepkgBuilder::build(&build_dir.join("PKGBUILD"), true)?
    };

    println!("Package ready: {}", built_pkg.display());

    use std::process::Command;
    let status = Command::new("sudo")
        .args(["pacman", "-U", "--noconfirm", built_pkg.to_str().unwrap()])
        .status()
        .map_err(IiError::IoError)?;

    if !status.success() {
        return Err(IiError::PackageOperationFailed(format!(
            "Failed to install package: exit code {:?}",
            status.code()
        )));
    }

    Ok(final_pkg_info)
}

/// Generate PKGBUILD content for a cross-distro package.
pub(crate) fn generate_pkgbuild_for_cross(
    config: &Config,
    pkg_info: &PackageInfo,
    update_info: &UpdateInfo,
) -> Result<String> {
    let pkgname = pkg_info.name.clone();
    let pkgver = pkg_info.version.replace('-', "_");
    let source_url = &pkg_info.url;

    let (depends, makedepends, package_func) = match update_info.repo_type.as_str() {
        "deb" => (
            "('dpkg')".to_string(),
            "()".to_string(),
            generate_deb_package_func(pkg_info),
        ),
        "rpm" => (
            "('rpmextract')".to_string(),
            "()".to_string(),
            generate_rpm_package_func(pkg_info),
        ),
        "tarball" => {
            let repos = config.list_repos()?;
            let repo = repos
                .iter()
                .find(|r| r.name == update_info.repo_name)
                .ok_or_else(|| IiError::RepoNotFound(update_info.repo_name.clone()))?;

            if let RepoType::Tarball { install_path, .. } = &repo.repo_type {
                (
                    "()".to_string(),
                    "()".to_string(),
                    generate_tarball_package_func(pkg_info, install_path),
                )
            } else {
                return Err(IiError::ConfigParseError(
                    "Invalid repo type for tarball package".to_string(),
                ));
            }
        }
        _ => ("()".to_string(), "()".to_string(), String::new()),
    };

    let content = format!(
        r#"# Maintainer: ii-cross-generator
pkgname={}
pkgver={}
pkgrel=1
pkgdesc="Cross-distro package: {}"
arch=('x86_64')
url="{}"
license=('unknown')
depends={}
makedepends={}
options=('!strip' '!debug')
PKGEXT='.pkg.tar'
source=("{}")
sha256sums=('SKIP')

package() {{
{}
}}
"#,
        pkgname, pkgver, pkg_info.name, update_info.repo_name, depends, makedepends, source_url, package_func
    );

    Ok(content)
}

fn generate_deb_package_func(pkg_info: &PackageInfo) -> String {
    format!(
        r#"    cd "$srcdir"
    ar x {}
    tar -xf data.tar.* -C "$pkgdir/"
"#,
        pkg_info.filename
    )
}

fn generate_rpm_package_func(pkg_info: &PackageInfo) -> String {
    format!(
        r#"    cd "$srcdir"
    rpmextract.sh {}
    cp -r * "$pkgdir/"
"#,
        pkg_info.filename
    )
}

fn generate_tarball_package_func(pkg_info: &PackageInfo, install_path: &str) -> String {
    format!(
        r#"    cd "$srcdir"
    mkdir -p "$pkgdir{1}"
    tar -xf {0} -C "$pkgdir{1}" --strip-components=1
"#,
        pkg_info.filename, install_path
    )
}

fn repo_type_for_history(repo_type: &RepoType) -> &'static str {
    match repo_type {
        RepoType::Deb { .. } => "deb",
        RepoType::Rpm { .. } => "rpm",
        RepoType::Tarball { .. } => "tarball",
    }
}

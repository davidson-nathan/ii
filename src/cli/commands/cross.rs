//! Cross-distro package management command handler

use crate::cli::CrossAction;
use crate::config::Config;
use crate::app::refresher::CrossRefresher;
use crate::app::updater::CrossUpdater;
use crate::core::errors::Result;
use crate::core::history::History;

/// Cross-distro package management
pub async fn cmd_cross(config: &Config, history: &mut History, action: CrossAction) -> Result<()> {
    match action {
        CrossAction::List => {
            cmd_cross_list(config, history).await?;
        }
        CrossAction::Refresh => {
            cmd_cross_refresh(config, history).await?;
        }
        CrossAction::Update { package } => {
            cmd_cross_update(config, history, package).await?;
        }
        CrossAction::Search { package } => {
            cmd_cross_search(config, &package).await?;
        }
        CrossAction::Install { packages } => {
            cmd_cross_install(config, history, packages).await?;
        }
    }
    Ok(())
}

/// List installed cross-distro packages
pub async fn cmd_cross_list(config: &Config, history: &History) -> Result<()> {
    tracing::info!("Listing cross-distro packages");

    let repos = config.list_repos()?;
    if repos.is_empty() {
        println!("No repositories configured.");
        println!("Add a repository with: ii repo add <type> <name> <url>");
        return Ok(());
    }

    println!("Cross-Distro Packages");
    println!("=====================");
    println!();

    // Get installed packages
    let installed_packages = history.list_cross_packages()?;

    if installed_packages.is_empty() {
        println!("No cross-distro packages installed.");
        println!();
        println!("Configured repositories:");
        println!();

        for repo in &repos {
            println!("  - {} ({:?})", repo.name, repo.repo_type);
            println!("    URL: {}", repo.url);
        }

        println!();
        println!("Use 'ii cross refresh' to check for available packages.");
        println!("Use 'ii cross update' to install packages from repositories.");
    } else {
        println!("Installed Packages:");
        println!("------------------");
        println!();

        for pkg in &installed_packages {
            let update_status = if pkg.has_update() {
                format!(
                    " (update available: {} -> {})",
                    pkg.version,
                    pkg.latest_available.as_deref().unwrap_or("unknown")
                )
            } else {
                String::new()
            };
            println!(
                "  {} v{} [{}] from {}{}{}",
                pkg.name, pkg.version, pkg.repo_type, pkg.repo_name, pkg.install_date, update_status
            );
        }

        println!();
        println!("Use 'ii cross refresh' to check for updates.");
        println!("Use 'ii cross update <package>' to update a specific package.");
        println!("Use 'ii cross update' to update all packages.");
    }

    Ok(())
}

/// Refresh metadata from all repositories
pub async fn cmd_cross_refresh(config: &Config, history: &History) -> Result<()> {
    tracing::info!("Refreshing cross-distro repository metadata");

    let repos = config.list_repos()?;
    if repos.is_empty() {
        println!("No repositories configured.");
        return Ok(());
    }

    println!("Refreshing metadata from {} repositories...", repos.len());

    let refresher = CrossRefresher::new(config.clone())?;
    let result = refresher.refresh_all(history).await?;

    println!();
    for detail in &result.details {
        if let Some(error) = &detail.error {
            println!("  {} ... FAILED: {}", detail.repo_name, error);
        } else if detail.cached {
            println!(
                "  {} ... CACHED (version: {})",
                detail.repo_name,
                detail.version.as_deref().unwrap_or("N/A")
            );
        } else {
            println!(
                "  {} ... OK (version: {})",
                detail.repo_name,
                detail.version.as_deref().unwrap_or("N/A")
            );
        }
    }

    println!();
    println!(
        "Refreshed: {}, Cached: {}, Errors: {}",
        result.refreshed, result.cached, result.errors
    );

    Ok(())
}

/// Update cross-distro packages
pub async fn cmd_cross_update(
    config: &Config,
    history: &mut History,
    package: Option<String>,
) -> Result<()> {
    match package {
        Some(pkg_name) => {
            tracing::info!("Updating cross-distro package: {}", pkg_name);
            cmd_cross_update_single(config, history, &pkg_name).await?;
        }
        None => {
            tracing::info!("Updating all cross-distro packages");
            cmd_cross_update_all(config, history).await?;
        }
    }
    Ok(())
}

/// Update a single cross-distro package
pub async fn cmd_cross_update_single(config: &Config, history: &mut History, pkg_name: &str) -> Result<()> {
    let updater = CrossUpdater::new(config.clone());

    // Check if package is installed
    let installed = history.get_cross_package(pkg_name)?;
    if installed.is_none() {
        println!(
            "Package '{}' is not installed as a cross-distro package.",
            pkg_name
        );
        println!("Use 'ii install {}' to install it first.", pkg_name);
        return Ok(());
    }

    let installed_pkg = installed.unwrap();
    println!(
        "Checking for updates to '{}' (current: {})...",
        pkg_name, installed_pkg.version
    );

    // Check for updates
    let update_info = match updater.check_update_for_package(history, pkg_name).await? {
        Some(info) => info,
        None => {
            println!(
                "Package '{}' is already up to date ({}).",
                pkg_name, installed_pkg.version
            );
            return Ok(());
        }
    };

    println!(
        "Update available: {} -> {}",
        update_info.current_version, update_info.latest_version
    );

    // Perform update
    println!("Downloading {}...", update_info.package_info.filename);

    // Download package
    let download_path = config.cache_dir.join(&update_info.package_info.filename);
    
    if download_path.exists() {
        println!("Package already exists in cache: {}", download_path.display());
    } else {
        let mut downloader = crate::infra::download::Downloader::new()
            .with_rate_limiter(config.rate_limiter.clone());
        downloader
            .download(&update_info.package_info.url, &download_path)
            .await?;
    }

    println!("Downloaded to: {}", download_path.display());

    // Generate PKGBUILD for foreign package
    let build_dir = config.build_root.join(format!("ii-cross-{}", pkg_name));
    std::fs::create_dir_all(&build_dir)?;

    let pkgbuild_content = generate_pkgbuild_for_cross(&update_info.package_info, &update_info)?;
    std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

    println!("Building package...");

    // Build and install
    let built_pkg = crate::builder::MakepkgBuilder::build(&build_dir.join("PKGBUILD"), true)?;
    println!("Built: {}", built_pkg.display());

    // Install package using pacman
    use std::process::Command;
    let status = Command::new("sudo")
        .args(["pacman", "-U", "--noconfirm", built_pkg.to_str().unwrap()])
        .status()
        .map_err(|e| crate::core::errors::IiError::IoError(e))?;

    if !status.success() {
        return Err(crate::core::errors::IiError::PackageOperationFailed(format!(
            "Failed to install package: exit code {:?}",
            status.code()
        )));
    }

    // Update database
    history.update_cross_package_version(pkg_name, &update_info.latest_version)?;

    println!(
        "Successfully updated '{}' to version {}.",
        pkg_name, update_info.latest_version
    );

    Ok(())
}

/// Update all cross-distro packages with available updates
pub async fn cmd_cross_update_all(config: &Config, history: &mut History) -> Result<()> {
    let updater = CrossUpdater::new(config.clone());
    let packages = history.list_cross_packages()?;

    if packages.is_empty() {
        println!("No cross-distro packages installed.");
        return Ok(());
    }

    println!(
        "Checking {} installed cross-distro packages for updates...",
        packages.len()
    );
    println!();

    let updates = updater.check_updates(history).await?;

    if updates.is_empty() {
        println!("All packages are up to date.");
        return Ok(());
    }

    println!("{} update(s) available:", updates.len());
    for update in &updates {
        println!(
            "  - {}: {} -> {}",
            update.name, update.current_version, update.latest_version
        );
    }
    println!();

    // Update each package
    let mut success_count = 0;
    let mut error_count = 0;

    for update in updates {
        println!("Updating {} ...", update.name);
        match updater.update_package(history, &update.name).await {
            Ok(result) => {
                if result.success {
                    success_count += 1;
                    println!("  {}", result.message);
                } else {
                    error_count += 1;
                    eprintln!("  Error: {}", result.message);
                }
            }
            Err(e) => {
                error_count += 1;
                eprintln!("  Error: {}", e);
            }
        }
    }

    println!();
    println!(
        "Update complete: {} succeeded, {} failed",
        success_count, error_count
    );

    Ok(())
}

/// Generate PKGBUILD content for a cross-distro package
fn generate_pkgbuild_for_cross(
    pkg_info: &crate::backends::cross::manager::PackageInfo,
    update_info: &crate::app::updater::UpdateInfo,
) -> Result<String> {
    use crate::config::RepoType;

    let pkgname = pkg_info.name.clone();
    let pkgver = pkg_info.version.replace('-', "_");
    let source_url = &pkg_info.url;

    // Determine repo type from update_info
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
            // For tarball, we need to get the install path from the repo config
            let repos = crate::config::Config::new()?.list_repos()?;
            let repo = repos
                .iter()
                .find(|r| r.name == update_info.repo_name)
                .ok_or_else(|| crate::core::errors::IiError::RepoNotFound(update_info.repo_name.clone()))?;

            if let RepoType::Tarball { install_path, .. } = &repo.repo_type {
                (
                    "()".to_string(),
                    "()".to_string(),
                    generate_tarball_package_func(pkg_info, install_path),
                )
            } else {
                return Err(crate::core::errors::IiError::ConfigParseError(
                    "Invalid repo type for tarball package".to_string(),
                ));
            }
        }
        _ => (
            "()".to_string(),
            "()".to_string(),
            String::new(),
        ),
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

/// Generate package() function for DEB packages
fn generate_deb_package_func(pkg_info: &crate::backends::cross::manager::PackageInfo) -> String {
    format!(
        r#"    cd "$srcdir"
    ar x {}
    tar -xf data.tar.* -C "$pkgdir/"
"#,
        pkg_info.filename
    )
}

/// Generate package() function for RPM packages
fn generate_rpm_package_func(pkg_info: &crate::backends::cross::manager::PackageInfo) -> String {
    format!(
        r#"    cd "$srcdir"
    rpmextract.sh {}
    cp -r * "$pkgdir/"
"#,
        pkg_info.filename
    )
}

/// Generate package() function for Tarball packages
fn generate_tarball_package_func(pkg_info: &crate::backends::cross::manager::PackageInfo, install_path: &str) -> String {
    format!(
        r#"    cd "$srcdir"
    mkdir -p "$pkgdir{1}"
    tar -xf {0} -C "$pkgdir{1}" --strip-components=1
"#,
        pkg_info.filename, install_path
    )
}

/// Search for a package in configured repositories
pub async fn cmd_cross_search(config: &Config, package: &str) -> Result<()> {
    tracing::info!("Searching for package: {}", package);

    let repo_manager = crate::backends::cross::RepoManager::new(config.clone());
    let repos = config.list_repos()?;

    println!(
        "Searching for '{}' in {} configured repositories:",
        package,
        repos.len()
    );
    println!("----------------------------------------------------------------");

    let mut found = false;

    for repo in &repos {
        if !repo.enabled {
            continue;
        }

        match repo_manager.search_repo(repo, package).await {
            Ok(Some(pkg_info)) => {
                println!(
                    "[{}] {} v{} ({})",
                    repo.name, pkg_info.name, pkg_info.version, pkg_info.filename
                );
                println!("    URL: {}", pkg_info.url);
                if let Some(sha) = &pkg_info.sha256 {
                    println!("    SHA256: {}", sha);
                }
                println!();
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

    if !found {
        println!(
            "Package '{}' not found in any configured repository.",
            package
        );
        println!("\nTip: Add a repository using 'ii repo add <type> <name> <url>'");
    }

    Ok(())
}

/// Install packages from configured repositories
///
/// Supports package prefixes to filter by repository type:
/// - rpm:package-name  - Search only RPM repositories
/// - deb:package-name  - Search only DEB repositories
/// - tar:package-name  - Search only tarball repositories
/// - package-name      - Search all repository types
pub async fn cmd_cross_install(config: &Config, history: &mut History, packages: Vec<String>) -> Result<()> {
    tracing::info!("Installing cross-distro packages: {:?}", packages);

    let repo_manager = crate::backends::cross::RepoManager::new(config.clone());
    let repos = config.list_repos()?;

    if repos.is_empty() {
        println!("No repositories configured.");
        println!("Add a repository with: ii repo add <type> <name> <url>");
        return Ok(());
    }

    let mut failed_packages: Vec<(String, String)> = Vec::new();

    for package_spec in &packages {
        // Parse package specification to extract prefix and package name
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

        // Find package in appropriate repositories
        let result = find_package_in_repos(&repo_manager, &repos, &package_name, repo_type_filter.as_deref()).await;

        match result {
            Ok((repo, pkg_info)) => {
                println!(
                    "Found {} in repository [{}] (version: {})",
                    package_name, repo.name, pkg_info.version
                );

                // Install the package
                match install_cross_package(config, &repo, &pkg_info).await {
                    Ok(final_info) => {
                        // Record in history
                        history.record_cross_package(
                            &final_info.name,
                            &final_info.version,
                            &repo.name,
                            match &repo.repo_type {
                                crate::config::RepoType::Deb { .. } => "deb",
                                crate::config::RepoType::Rpm { .. } => "rpm",
                                crate::config::RepoType::Tarball { .. } => "tarball",
                            },
                        )?;
                        println!("Successfully installed '{}' from repository '{}'.", final_info.name, repo.name);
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

    // Report any failures at end
    if !failed_packages.is_empty() {
        let error_msg = failed_packages
            .iter()
            .map(|(pkg, msg)| format!("{} ({})", pkg, msg))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(crate::core::errors::IiError::PackageNotFoundInRepo(
            failed_packages[0].0.clone(),
            error_msg,
        ));
    }

    Ok(())
}

/// Parse package specification to extract optional prefix and package name
///
/// Returns (optional_repo_type_filter, package_name)
fn parse_package_spec(spec: &str) -> Result<(Option<String>, String)> {
    if let Some(rest) = spec.strip_prefix("rpm:") {
        Ok((Some("rpm".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("deb:") {
        Ok((Some("deb".to_string()), rest.to_string()))
    } else if let Some(rest) = spec.strip_prefix("tar:") {
        Ok((Some("tar".to_string()), rest.to_string()))
    } else {
        // No prefix - search all repository types
        Ok((None, spec.to_string()))
    }
}

/// Find a package in repositories, optionally filtering by repository type
async fn find_package_in_repos(
    repo_manager: &crate::backends::cross::RepoManager,
    repos: &[crate::config::RepoConfig],
    package: &str,
    repo_type_filter: Option<&str>,
) -> Result<(crate::config::RepoConfig, crate::backends::cross::manager::PackageInfo)> {
    let mut errors: Vec<(String, crate::core::errors::IiError)> = Vec::new();

    for repo in repos {
        if !repo.enabled {
            continue;
        }

        // Apply repository type filter if specified
        if let Some(filter) = repo_type_filter {
            let repo_type_str = match &repo.repo_type {
                crate::config::RepoType::Deb { .. } => "deb",
                crate::config::RepoType::Rpm { .. } => "rpm",
                crate::config::RepoType::Tarball { .. } => "tar",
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

    Err(crate::core::errors::IiError::PackageNotFoundInRepo(
        package.to_string(),
        error_msg,
    ))
}

/// Install a cross-distro package
async fn install_cross_package(
    config: &Config,
    repo: &crate::config::RepoConfig,
    pkg_info: &crate::backends::cross::manager::PackageInfo,
) -> Result<crate::backends::cross::manager::PackageInfo> {
    // Download package
    let download_path = config.cache_dir.join(&pkg_info.filename);
    
    // Check if package already exists in cache
    if download_path.exists() {
        println!("Package found in cache: {}", download_path.display());
        // We could verify checksum here if we had it and it was reliable
    } else {
        if crate::security::Security::is_root() {
            // Use privilege separation
             // Note: cache_dir usually owned by root or user. If root, we must ensure dropped user can write.
             // But config.cache_dir might be /var/lib/ii/cache (root owned).
             // If we drop to nobody, they can't write there.
             // Strategy: Download to temp dir that we chown, then move to cache.
             
             let temp_dir = tempfile::TempDir::new().map_err(|e| crate::core::errors::IiError::IoError(e))?;
             let temp_file = temp_dir.path().join(&pkg_info.filename);
             
             crate::worker::Worker::spawn_download(&pkg_info.url, &temp_file, None, &config.worker_user, temp_dir.path())?;
             
             // Move to final location
             std::fs::rename(&temp_file, &download_path).map_err(|e| crate::core::errors::IiError::IoError(e))?;
             
             println!("Downloaded via worker to: {}", download_path.display());
        } else {
            let mut downloader = crate::infra::download::Downloader::new()
                .with_rate_limiter(config.rate_limiter.clone());
            downloader.download(&pkg_info.url, &download_path).await?;
            println!("Downloaded to: {}", download_path.display());
        }
    }

    // Inspect tarball to infer better package info (name) if it's a tarball repo
    let mut final_pkg_info = pkg_info.clone();
    let is_tarball_repo = matches!(repo.repo_type, crate::config::RepoType::Tarball { .. });

    if is_tarball_repo {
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

    // Generate PKGBUILD for cross package
    let build_dir = config.build_root.join(format!("ii-cross-{}", final_pkg_info.name));
    std::fs::create_dir_all(&build_dir)?;

    // Create update info for PKGBUILD generation
    let update_info = crate::app::updater::UpdateInfo {
        name: final_pkg_info.name.clone(),
        current_version: final_pkg_info.version.clone(),
        latest_version: final_pkg_info.version.clone(),
        repo_name: repo.name.clone(),
        repo_type: match &repo.repo_type {
            crate::config::RepoType::Deb { .. } => "deb".to_string(),
            crate::config::RepoType::Rpm { .. } => "rpm".to_string(),
            crate::config::RepoType::Tarball { .. } => "tarball".to_string(),
        },
        package_info: final_pkg_info.clone(),
    };

    let pkgbuild_content = generate_pkgbuild_for_cross(&final_pkg_info, &update_info)?;
    std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

    // Check for existing built package in the build directory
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
        // Build and install
        crate::builder::MakepkgBuilder::build(&build_dir.join("PKGBUILD"), true)?
    };

    println!("Package ready: {}", built_pkg.display());

    // Install package using pacman
    use std::process::Command;
    let status = Command::new("sudo")
        .args(["pacman", "-U", "--noconfirm", built_pkg.to_str().unwrap()])
        .status()
        .map_err(|e| crate::core::errors::IiError::IoError(e))?;

    if !status.success() {
        return Err(crate::core::errors::IiError::PackageOperationFailed(format!(
            "Failed to install package: exit code {:?}",
            status.code()
        )));
    }

    Ok(final_pkg_info)
}

/// Synchronous wrapper for cmd_cross
pub fn cmd_cross_sync(config: &Config, history: &mut History, action: CrossAction) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .map_err(|e| crate::core::errors::IiError::Unknown(format!("No tokio runtime available: {}", e)))?
        .block_on(cmd_cross(config, history, action))
}

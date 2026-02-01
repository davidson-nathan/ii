//! Cross-distro package management command handler

use crate::cli::CrossAction;
use crate::config::Config;
use crate::cross_refresher::CrossRefresher;
use crate::cross_updater::CrossUpdater;
use crate::error::Result;
use crate::history::History;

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
    let mut downloader = crate::download::Downloader::new();
    downloader
        .download(&update_info.package_info.url, &download_path)
        .await?;

    println!("Downloaded to: {}", download_path.display());

    // Generate PKGBUILD for foreign package
    let build_dir = config.build_root.join(format!("ii-cross-{}", pkg_name));
    std::fs::create_dir_all(&build_dir)?;

    let pkgbuild_content = generate_pkgbuild_for_cross(&update_info.package_info, &update_info)?;
    std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

    println!("Building package...");

    // Build and install
    let built_pkg = crate::builder::MakepkgBuilder::build(&build_dir, true)?;
    println!("Built: {}", built_pkg.display());

    // Install package using pacman
    use std::process::Command;
    let status = Command::new("sudo")
        .args(["pacman", "-U", "--noconfirm", built_pkg.to_str().unwrap()])
        .status()
        .map_err(|e| crate::error::IiError::IoError(e))?;

    if !status.success() {
        return Err(crate::error::IiError::PackageOperationFailed(format!(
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
    pkg_info: &crate::repo::manager::PackageInfo,
    update_info: &crate::cross_updater::UpdateInfo,
) -> Result<String> {
    use crate::config::RepoType;

    let pkgname = format!("ii-cross-{}", pkg_info.name);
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
                .ok_or_else(|| crate::error::IiError::RepoNotFound(update_info.repo_name.clone()))?;

            if let RepoType::Tarball { install_path, .. } = &repo.repo_type {
                (
                    "()".to_string(),
                    "()".to_string(),
                    generate_tarball_package_func(pkg_info, install_path),
                )
            } else {
                return Err(crate::error::IiError::ConfigParseError(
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
fn generate_deb_package_func(pkg_info: &crate::repo::manager::PackageInfo) -> String {
    format!(
        r#"    cd "$srcdir"
    ar x {}
    tar -xf data.tar.* -C "$pkgdir/"
"#,
        pkg_info.filename
    )
}

/// Generate package() function for RPM packages
fn generate_rpm_package_func(pkg_info: &crate::repo::manager::PackageInfo) -> String {
    format!(
        r#"    cd "$srcdir"
    rpmextract.sh {}
    cp -r * "$pkgdir/"
"#,
        pkg_info.filename
    )
}

/// Generate package() function for Tarball packages
fn generate_tarball_package_func(pkg_info: &crate::repo::manager::PackageInfo, install_path: &str) -> String {
    format!(
        r#"    cd "$srcdir"
    mkdir -p "$pkgdir{1}"
    tar -xf {0} -C "$pkgdir{1}" --strip-components=1
"#,
        pkg_info.filename, install_path
    )
}

/// Synchronous wrapper for cmd_cross
pub fn cmd_cross_sync(config: &Config, history: &mut History, action: CrossAction) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .map_err(|e| crate::error::IiError::Unknown(format!("No tokio runtime available: {}", e)))?
        .block_on(cmd_cross(config, history, action))
}

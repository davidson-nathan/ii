mod builder;
mod cli;
mod config;
mod cross_refresher;
mod cross_updater;
mod distro;
mod download;
mod error;
mod history;
mod install_mode;
mod loading;
mod package_manager;
mod package_type;
mod rate_limiter;
mod repo;

use builder::{MakepkgBuilder, PkgBuildGenerator};
use clap::Parser;
use cli::{Cli, Commands, CrossAction, RepoAction, RepoTypeArg};
use config::{Config, ConfigMode, RepoConfig, RepoType};
use distro::Distro;
use error::{IiError, Result};
use history::{Action, History};
use install_mode::InstallContext;
use loading::{AsyncLoadingAnimator, LoadingAnimation, LoadingAnimator};
use package_manager::PackageManagerExecutor;
use package_type::{InstallMode, PackageType};
use repo::manager::{PackageInfo, RepoManager};
use tracing_subscriber::prelude::*;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Safely check if the current process is running as root (effective user ID 0)
///
/// This function uses libc::geteuid() which is safe to call as it doesn't require
/// any special conditions and simply returns the effective user ID of the process.
/// The unsafe block is necessary because FFI calls are inherently unsafe in Rust,
/// but this particular call is safe as it doesn't dereference any raw pointers
/// or cause undefined behavior.
fn is_running_as_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

/// Determine the configuration mode based on CLI flags and system privileges
fn determine_config_mode(cli: &Cli) -> Result<ConfigMode> {
    // Check for conflicting flags
    if cli.system && cli.user {
        return Err(IiError::ConfigParseError(
            "Cannot specify both --system and --user flags".to_string(),
        ));
    }

    // If --system flag is specified, use system mode
    if cli.system {
        return Ok(ConfigMode::System);
    }

    // If --user flag is specified, use user mode
    if cli.user {
        return Ok(ConfigMode::User);
    }

    // Auto-detect: use system mode if running as root, otherwise user mode
    let is_root = is_running_as_root();
    if is_root {
        Ok(ConfigMode::System)
    } else {
        Ok(ConfigMode::User)
    }
}

/// Initialize logging with file and console output
fn init_logging(config: &Config, verbose: bool) -> Result<()> {
    // Create log file with timestamp
    let log_file = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .write(true)
        .open(&config.log_path)
        .map_err(|e| IiError::IoError(e))?;

    // Set log level based on verbose flag
    // Default: WARN (quiet mode), with --verbose: INFO
    let log_level = if verbose {
        tracing_subscriber::filter::LevelFilter::INFO
    } else {
        tracing_subscriber::filter::LevelFilter::WARN
    };

    // Configure tracing with both console and file output
    let file_layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(log_file)
        .with_target(true)
        .with_level(true)
        .boxed();

    let console_layer = tracing_subscriber::fmt::layer()
        .with_target(true)
        .with_level(true)
        .boxed();

    tracing_subscriber::registry()
        .with(console_layer)
        .with(file_layer)
        .with(log_level)
        .init();

    Ok(())
}

/// Main entry point for ii
#[tokio::main]
async fn main() -> Result<()> {
    // Parse CLI arguments first to get animation preference
    let cli = Cli::parse();

    // Handle demo mode
    if cli.demo {
        cmd_demo(&cli);
        return Ok(());
    }

    // Determine configuration mode based on CLI flags and privileges
    let config_mode = determine_config_mode(&cli)?;

    // Create configuration with the determined mode
    let mut config = match config_mode {
        ConfigMode::System => {
            // Try system config first, fall back to user if not accessible
            match Config::system() {
                Ok(system_config) => {
                    tracing::info!("Using system-wide configuration");
                    system_config
                }
                Err(e) => {
                    tracing::warn!(
                        "System configuration not accessible ({}), falling back to user configuration",
                        e
                    );
                    Config::new()?
                }
            }
        }
        ConfigMode::User => {
            tracing::info!("Using user-local configuration");
            Config::new()?
        }
    };

    config.ensure_directories()?;

    // Set loading animation from CLI argument
    if let Some(animation) = LoadingAnimation::from_str(&cli.animation) {
        config.set_loading_animation(animation);
    } else {
        eprintln!(
            "Invalid animation type '{}'. Using bar animation.",
            cli.animation
        );
        config.set_loading_animation(LoadingAnimation::Bar);
    }

    // Set dry run mode from CLI argument
    if cli.dry_run {
        config.set_dry_run(true);
    }

    // Initialize logging with file and console output
    init_logging(&config, cli.verbose)?;

    tracing::info!("ii v{} starting", VERSION);
    tracing::info!("Loading animation: {}", config.loading_animation());
    tracing::info!("Configuration mode: {:?}", config.mode);

    if cli.verbose {
        println!("Verbose mode enabled.");
    }

    if cli.dry_run {
        println!("Dry run mode enabled - commands will not be executed.");
    }

    // Initialize history database
    let mut history = History::new(&config.db_path)?;
    history.init()?;
    history.init_cross_packages()?;

    // Dispatch commands
    match cli.command {
        Commands::Install { packages } => {
            let mut pm = PackageManagerExecutor::new()?
                .with_sudo()
                .with_animation(config.loading_animation());
            if config.dry_run() {
                pm = pm.with_dry_run();
            }
            cmd_install(&config, &history, packages, pm, cli.user, cli.system).await?;
        }
        Commands::Remove { packages } => {
            cmd_remove(&config, &history, packages)?;
        }
        Commands::Purge { packages } => {
            cmd_purge(&config, &history, packages)?;
        }
        Commands::Update => {
            cmd_update(&config, &history)?;
        }
        Commands::Refresh => {
            cmd_refresh(&config)?;
        }
        Commands::Ri { packages } => {
            let mut pm = PackageManagerExecutor::new()?
                .with_sudo()
                .with_animation(config.loading_animation());
            if config.dry_run() {
                pm = pm.with_dry_run();
            }
            cmd_refresh(&config)?;
            cmd_install(&config, &history, packages, pm, cli.user, cli.system).await?;
        }
        Commands::History { limit } => {
            cmd_history(&history, limit)?;
        }
        Commands::Undo { id } => {
            cmd_undo(&config, &mut history, id)?;
        }
        Commands::Repo { action } => {
            cmd_repo(&config, action)?;
        }
        Commands::Cross { action } => {
            cmd_cross(&config, &mut history, action).await?;
        }
        Commands::Version => {
            cmd_version();
        }
        Commands::Build { path, install } => {
            cmd_build(&config, &path, install)?;
        }
        Commands::Search { package } => {
            cmd_search(&config, &package).await?;
        }
    }

    Ok(())
}

/// Install packages with Smart User Mode
async fn cmd_install(
    config: &Config,
    history: &History,
    packages: Vec<String>,
    pm: PackageManagerExecutor,
    cli_user: bool,
    cli_system: bool,
) -> Result<()> {
    let repo_manager = RepoManager::new(config.clone());
    let is_root = is_running_as_root();

    tracing::info!("Installing packages: {:?}", packages);

    // Check if we're on Arch Linux (can build packages)
    let distro = Distro::detect()?;
    let can_build = matches!(distro, Distro::Arch | Distro::Manjaro | Distro::EndeavourOS);

    let mut failed_packages: Vec<(String, String)> = Vec::new();

    for package in &packages {
        // Detect package type
        let package_type = PackageType::detect(package)?;

        // Determine install mode based on package type and flags
        let context = InstallContext::determine(&package_type, cli_user, cli_system, is_root)?;

        // Show warning if needed
        if let Some(warning) = context.should_warn() {
            eprintln!("WARNING: {}", warning);
            eprintln!("Installing to {} (system-wide)", context.install_path);

            // Prompt user for confirmation
            eprint!("Do you want to continue? [y/N]: ");
            use std::io::{self, Write};
            io::stdout().flush().map_err(|e| IiError::IoError(e))?;

            let mut input = String::new();
            io::stdin()
                .read_line(&mut input)
                .map_err(|e| IiError::IoError(e))?;
            let input = input.trim().to_lowercase();
            if input != "y" && input != "yes" {
                eprintln!("Installation cancelled by user.");
                failed_packages.push((package.clone(), "cancelled".to_string()));
                continue;
            }
        }

        // Show installation info
        println!(
            "Installing {} to {} ({})",
            package,
            context.install_path,
            if context.mode == InstallMode::System {
                "system-wide"
            } else {
                "user-local"
            }
        );

        // Perform installation based on package type
        match package_type {
            PackageType::Native => {
                // Native packages always use system-wide installation
                match pm.install(&[package.clone()]) {
                    Ok(_) => {
                        history.record_install(package)?;
                        tracing::info!(
                            "Successfully installed {} via native package manager",
                            package
                        );
                    }
                    Err(e) => {
                        tracing::error!("Failed to install {}: {}", package, e);
                        failed_packages
                            .push((package.clone(), "native package manager".to_string()));
                    }
                }
            }
            PackageType::Flatpak => {
                // Install Flatpak with user/system mode
                let user_mode = context.mode == InstallMode::User;
                match pm.install_flatpak(package, user_mode) {
                    Ok(_) => {
                        history.record_install(package)?;
                        tracing::info!("Successfully installed Flatpak package {}", package);
                    }
                    Err(e) => {
                        tracing::error!("Failed to install Flatpak {}: {}", package, e);
                        failed_packages.push((package.clone(), "Flatpak".to_string()));
                    }
                }
            }
            PackageType::AppImage => {
                // Install AppImage to specified path
                match pm.install_appimage(package, &context.install_path) {
                    Ok(_) => {
                        history.record_install(package)?;
                        tracing::info!("Successfully installed AppImage {}", package);
                    }
                    Err(e) => {
                        tracing::error!("Failed to install AppImage {}: {}", package, e);
                        failed_packages.push((package.clone(), "AppImage".to_string()));
                    }
                }
            }
            PackageType::Tarball => {
                // Tarball installation is a planned feature
                eprintln!("WARNING: Tarball installation is a planned feature that will be implemented in a future release.");
                eprintln!("         This functionality is not yet available.");
                failed_packages.push((package.clone(), "tarball".to_string()));
            }
            PackageType::CrossDistro => {
                // Handle cross-distro installation
                match pm.install_cross_distro(package, &context.install_path) {
                    Ok(_) => {
                        history.record_install(package)?;
                        tracing::info!("Successfully installed cross-distro package {}", package);
                    }
                    Err(e) => {
                        tracing::error!(
                            "Failed to install cross-distro package {}: {}",
                            package,
                            e
                        );
                        failed_packages.push((package.clone(), "cross-distro".to_string()));
                    }
                }
            }
            PackageType::Build => {
                // Build from source - not applicable for install command
                tracing::warn!(
                    "Build package type not applicable for install command: {}",
                    package
                );
                failed_packages.push((package.clone(), "build".to_string()));
            }
        }
    }

    // Report any failures at the end
    if !failed_packages.is_empty() {
        let error_msg = failed_packages
            .iter()
            .map(|(pkg, msg)| format!("{} (failed to install via {})", pkg, msg))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(IiError::PackageNotFoundInRepo(
            failed_packages[0].0.clone(),
            error_msg,
        ));
    }

    Ok(())
}

/// Try to build a foreign package from configured repositories
async fn try_build_foreign_package(
    config: &Config,
    repo_manager: &RepoManager,
    package: &str,
) -> Result<bool> {
    tracing::info!(
        "Attempting to build package {} from foreign repositories",
        package
    );

    match repo_manager.find_package(package).await {
        Ok((repo, pkg_info)) => {
            tracing::info!(
                "Found package {} in repo {} (version: {})",
                package,
                repo.name,
                pkg_info.version
            );

            // Download the package
            let pkg_path = download_foreign_package(config, &pkg_info).await?;

            // Generate PKGBUILD based on package type
            let pkgbuild_path = generate_pkgbuild(config, &repo, &pkg_info, &pkg_path)?;

            // Build and install using makepkg
            MakepkgBuilder::build_and_install(&pkgbuild_path, true)?;

            Ok(true)
        }
        Err(e) => {
            tracing::warn!(
                "Package {} not found in any configured repository: {}",
                package,
                e
            );
            Ok(false)
        }
    }
}

/// Download a foreign package
async fn download_foreign_package(
    config: &Config,
    pkg_info: &PackageInfo,
) -> Result<std::path::PathBuf> {
    let mut downloader = download::Downloader::new();
    let dest = config.cache_dir.join(&pkg_info.filename);

    tracing::info!("Downloading package from {}", pkg_info.url);
    downloader.download(&pkg_info.url, &dest).await?;

    // Verify SHA256 if available
    if let Some(expected_sha256) = &pkg_info.sha256 {
        let valid = downloader.verify_sha256(&dest, expected_sha256)?;
        if !valid {
            return Err(IiError::VerificationFailed(
                "SHA256 mismatch for downloaded package".to_string(),
            ));
        }
    }

    Ok(dest)
}

/// Generate PKGBUILD for foreign package
fn generate_pkgbuild(
    config: &Config,
    repo: &RepoConfig,
    pkg_info: &PackageInfo,
    pkg_path: &std::path::Path,
) -> Result<std::path::PathBuf> {
    let build_dir = config.build_root.join(&pkg_info.name);

    // Double-check pattern to mitigate TOCTOU race conditions
    match std::fs::symlink_metadata(&build_dir) {
        Ok(metadata) => {
            if !metadata.is_dir() || metadata.file_type().is_symlink() {
                return Err(IiError::BuildFailed(
                    "Build directory exists but is not a directory or is a symlink".to_string(),
                ));
            }
            // Directory exists and is safe, proceed
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(&build_dir).map_err(|e| {
                IiError::BuildFailed(format!("Failed to create build directory: {}", e))
            })?;
            // Verify what we created wasn't swapped (double-check)
            let metadata = std::fs::symlink_metadata(&build_dir).map_err(|e| {
                IiError::BuildFailed(format!("Failed to verify build directory: {}", e))
            })?;
            if metadata.file_type().is_symlink() {
                std::fs::remove_dir_all(&build_dir).map_err(|e| {
                    IiError::BuildFailed(format!("Race detected, cleanup failed: {}", e))
                })?;
                return Err(IiError::BuildFailed(
                    "Race condition detected on build directory".to_string(),
                ));
            }
        }
        Err(e) => {
            return Err(IiError::BuildFailed(format!(
                "Failed to stat build directory: {}",
                e
            )));
        }
    }

    let pkgbuild_content = PkgBuildGenerator::generate_from_foreign(
        &pkg_info.name,
        &pkg_info.version,
        &pkg_info.url,
        pkg_path,
        repo,
        &pkg_info.dependencies,
    )?;

    let pkgbuild_path = build_dir.join("PKGBUILD");
    std::fs::write(&pkgbuild_path, pkgbuild_content)?;

    tracing::info!("Generated PKGBUILD at {}", pkgbuild_path.display());

    Ok(pkgbuild_path)
}

/// Demo mode - shows loading animation demo with greeting
fn cmd_demo(cli: &Cli) {
    use std::io;
    let mut stdout = io::stdout();

    // Run the loading animation demo
    let animation = LoadingAnimation::from_str(&cli.animation).unwrap_or(LoadingAnimation::Random);
    let animator = LoadingAnimator::new(animation);
    animator.show(&mut stdout, &format!("Demo: {} process", cli.process), 3);

    // Print greeting
    if let Some(name) = &cli.name {
        println!("Hello, {}!", name);
    } else {
        println!("Hello, world!");
    }

    // Print verbose info if enabled
    if cli.verbose {
        println!("Verbose mode enabled.");
        println!("Animation: {}", cli.animation);

        println!("Process type: {}", cli.process);
    }
}

/// Remove packages
fn cmd_remove(config: &Config, history: &History, packages: Vec<String>) -> Result<()> {
    let mut pm = PackageManagerExecutor::new()?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Removing packages: {:?}", packages);

    for package in &packages {
        match pm.remove(&[package.clone()]) {
            Ok(_) => {
                history.record_remove(package)?;
                tracing::info!("Successfully removed {}", package);
            }
            Err(e) => {
                tracing::error!("Failed to remove {}: {}", package, e);
                return Err(e);
            }
        }
    }

    Ok(())
}

/// Purge packages (remove including configuration files)
fn cmd_purge(config: &Config, history: &History, packages: Vec<String>) -> Result<()> {
    let mut pm = PackageManagerExecutor::new()?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Purging packages: {:?}", packages);

    for package in &packages {
        match pm.purge(&[package.clone()]) {
            Ok(_) => {
                history.record_purge(package)?;
                tracing::info!("Successfully purged {}", package);
            }
            Err(e) => {
                tracing::error!("Failed to purge {}: {}", package, e);
                return Err(e);
            }
        }
    }

    Ok(())
}

/// Update all packages
fn cmd_update(config: &Config, history: &History) -> Result<()> {
    let mut pm = PackageManagerExecutor::new()?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Updating all packages");

    match pm.update() {
        Ok(_) => {
            tracing::info!("Successfully updated package lists");
        }
        Err(e) => {
            tracing::error!("Failed to update: {}", e);
            return Err(e);
        }
    }

    match pm.upgrade() {
        Ok(_) => {
            history.record(Action::Install, "system-upgrade", true, None)?;
            tracing::info!("Successfully upgraded all packages");
        }
        Err(e) => {
            tracing::error!("Failed to upgrade: {}", e);
            return Err(e);
        }
    }

    Ok(())
}

/// Refresh package manager cache
fn cmd_refresh(config: &Config) -> Result<()> {
    let mut pm = PackageManagerExecutor::new()?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Refreshing package cache");

    match pm.refresh() {
        Ok(_) => {
            tracing::info!("Successfully refreshed package cache");
        }
        Err(e) => {
            tracing::error!("Failed to refresh: {}", e);
            return Err(e);
        }
    }

    Ok(())
}

/// Show operation history
fn cmd_history(history: &History, limit: Option<usize>) -> Result<()> {
    let operations = history.list(limit)?;
    for op in &operations {
        println!(
            "[{}] {} - {} at {}",
            op.id, op.action, op.package, op.timestamp
        );
    }

    Ok(())
}

/// Undo an operation
fn cmd_undo(config: &Config, history: &mut History, id: i64) -> Result<()> {
    tracing::info!("Undoing operation {}", id);

    let op = history.undo(id)?;

    let mut pm = PackageManagerExecutor::new()?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    match op.action {
        Action::Install => {
            // Undo install = remove
            pm.remove(&[op.package])?;
        }
        Action::Remove => {
            // Undo remove = install
            pm.install(&[op.package])?;
        }
        Action::InstallSys => {
            // Undo install-sys = remove
            pm.remove(&[op.package])?;
        }
        Action::Purge => {
            // Undo purge = install
            pm.install(&[op.package])?;
        }
    }

    tracing::info!("Successfully undid operation {}", id);

    Ok(())
}

/// Repository management
fn cmd_repo(config: &Config, action: RepoAction) -> Result<()> {
    match action {
        RepoAction::Add {
            repo_type,
            name,
            url,
            dist,
            component,
            archive_type,
            install_path,
        } => {
            let repo_type = match repo_type {
                RepoTypeArg::Deb => RepoType::Deb {
                    dist: dist.unwrap_or_else(|| "jammy".to_string()),
                    component: component.unwrap_or_else(|| "main".to_string()),
                },
                RepoTypeArg::Rpm => RepoType::Rpm,
                RepoTypeArg::Tarball => RepoType::Tarball {
                    archive_type: archive_type.unwrap_or_else(|| "tar.gz".to_string()),
                    install_path: install_path.unwrap_or_else(|| "/usr/local".to_string()),
                },
            };

            let repo = RepoConfig::new(name.clone(), repo_type, url)?;
            config.save_repo(&repo)?;

            tracing::info!("Added repository: {}", name);
        }
        RepoAction::List => {
            let repos = config.list_repos()?;

            println!("Configured Repositories:");
            println!("------------------------");

            for repo in &repos {
                println!("- {} ({:?})", repo.name, repo.repo_type);
            }

            tracing::info!("Found {} configured repositories", repos.len());
        }
        RepoAction::Remove { name } => {
            config.remove_repo(&name)?;
            tracing::info!("Removed repository: {}", name);
        }
        RepoAction::Search { package } => {
            tracing::info!("Searching for {} in configured repositories", package);
            // TODO: Implement repository search
        }
    }

    Ok(())
}

/// Show version information
fn cmd_version() {
    println!("ii v{} - Install It", VERSION);
    println!("Universal Package Manager");
}

/// Build a package from source
fn cmd_build(_config: &Config, path: &std::path::Path, install: bool) -> Result<()> {
    tracing::info!("Building package from {}", path.display());

    if !path.exists() {
        return Err(IiError::FileNotFound(path.to_path_buf()));
    }

    // Canonicalize to resolve any symlinks or ../
    let canonical_path = path.canonicalize().map_err(|e| IiError::IoError(e))?;

    // Verify PKGBUILD exists
    let pkgbuild_path = canonical_path.join("PKGBUILD");
    if !pkgbuild_path.exists() {
        return Err(IiError::BuildFailed(
            "PKGBUILD not found in specified path".to_string(),
        ));
    }

    // Build the package using makepkg
    if install {
        MakepkgBuilder::build_and_install(&canonical_path, true)?;
        tracing::info!("Package built and installed successfully");
    } else {
        let pkg_path = MakepkgBuilder::build(&canonical_path, true)?;
        tracing::info!("Package built successfully: {}", pkg_path.display());
    }

    Ok(())
}

/// Cross-distro package management
async fn cmd_cross(config: &Config, history: &mut History, action: CrossAction) -> Result<()> {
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
async fn cmd_cross_list(config: &Config, history: &History) -> Result<()> {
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
                "  {} v{} [{}] from {} ({}){}",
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
async fn cmd_cross_refresh(config: &Config, history: &History) -> Result<()> {
    tracing::info!("Refreshing cross-distro repository metadata");

    let repos = config.list_repos()?;
    if repos.is_empty() {
        println!("No repositories configured.");
        return Ok(());
    }

    println!("Refreshing metadata from {} repositories...", repos.len());

    let refresher = cross_refresher::CrossRefresher::new(config.clone())?;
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
async fn cmd_cross_update(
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
async fn cmd_cross_update_single(config: &Config, history: &mut History, pkg_name: &str) -> Result<()> {
    let updater = cross_updater::CrossUpdater::new(config.clone());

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

    // Perform the update
    println!("Downloading {}...", update_info.package_info.filename);

    // Download the package
    let download_path = config.cache_dir.join(&update_info.package_info.filename);
    let mut downloader = crate::download::Downloader::new();
    downloader
        .download(&update_info.package_info.url, &download_path)
        .await?;

    println!("Downloaded to: {}", download_path.display());

    // Generate PKGBUILD for the foreign package
    let build_dir = config.build_root.join(format!("ii-cross-{}", pkg_name));
    std::fs::create_dir_all(&build_dir)?;

    let pkgbuild_content = generate_pkgbuild_for_cross(&update_info.package_info, &update_info)?;
    std::fs::write(build_dir.join("PKGBUILD"), pkgbuild_content)?;

    println!("Building package...");

    // Build and install
    let built_pkg = builder::MakepkgBuilder::build(&build_dir, true)?;
    println!("Built: {}", built_pkg.display());

    // Install the package using pacman
    use std::process::Command;
    let status = Command::new("sudo")
        .args(["pacman", "-U", "--noconfirm", built_pkg.to_str().unwrap()])
        .status()
        .map_err(|e| IiError::IoError(e))?;

    if !status.success() {
        return Err(IiError::PackageOperationFailed(format!(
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
async fn cmd_cross_update_all(config: &Config, history: &mut History) -> Result<()> {
    let updater = cross_updater::CrossUpdater::new(config.clone());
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
    pkg_info: &PackageInfo,
    update_info: &cross_updater::UpdateInfo,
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
fn generate_deb_package_func(pkg_info: &PackageInfo) -> String {
    format!(
        r#"    cd "$srcdir"
    ar x {}
    tar -xf data.tar.* -C "$pkgdir/"
"#,
        pkg_info.filename
    )
}

/// Generate package() function for RPM packages
fn generate_rpm_package_func(pkg_info: &PackageInfo) -> String {
    format!(
        r#"    cd "$srcdir"
    rpmextract.sh {}
    cp -r * "$pkgdir/"
"#,
        pkg_info.filename
    )
}

/// Generate package() function for Tarball packages
fn generate_tarball_package_func(pkg_info: &PackageInfo, install_path: &str) -> String {
    format!(
        r#"    cd "$srcdir"
    mkdir -p "$pkgdir{1}"
    tar -xf {0} -C "$pkgdir{1}" --strip-components=1
"#,
        pkg_info.filename, install_path
    )
}

/// Search for a package
async fn cmd_search(config: &Config, package: &str) -> Result<()> {
    tracing::info!("Searching for package: {}", package);

    let repo_manager = RepoManager::new(config.clone());
    let repos = config.list_repos()?;

    println!(
        "Searching for '{}' in {} configured repositories:",
        package,
        repos.len()
    );
    println!("----------------------------------------------------------------");

    let mut found = false;

    for repo in &repos {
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

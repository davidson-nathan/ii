//! Repository management command handler

use crate::app::AppState;
use crate::backends::cross::{
    extract_repo_info_from_url_sync, has_deb_signature, has_repomd_signature, try_find_deb_key,
    try_find_rpm_key,
};
use crate::cli::{RepoAction, RepoTypeArg};
use crate::config::{RepoConfig, RepoType};
use crate::core::dal::sync::{ConfigSync, DriftReport, SyncReport};
use crate::core::errors::{IiError, Result};
use crate::infra::gpg;
use crate::infra::progress::Spinner;
use std::io::{self, Write};

/// Repository management
pub async fn cmd_repo(app_state: &AppState, action: RepoAction, verbose: bool) -> Result<()> {
    let config = &app_state.config;
    match action {
        RepoAction::Add {
            repo_type,
            name,
            mut url,
            mut dist,
            mut component,
            mut key_url,
            no_key,
            archive_type,
            install_path,
            extra_args,
        } => {
            // Validate that name is provided
            if name.is_empty() {
                return Err(IiError::ConfigParseError(
                    "Repository name is required. Usage: ii repo add <REPO_TYPE> <NAME> <URL> [OPTIONS]\n\n\
                     Example: ii repo add deb my-repo https://example.com/repo --dist jammy --component main\n\
                     Or: ii repo add deb my-repo https://example.com/repo jammy main".to_string()
                ));
            }

            // Check if repository already exists FIRST (before any network operations)
            if config.repo_exists(&name) {
                eprintln!("Repository '{}' already exists!", name);
                eprintln!("Existing repository will be overwritten with the new configuration.");
                eprintln!();
                eprint!("Do you want to continue? [y/N]: ");
                io::stdout().flush().map_err(IiError::IoError)?;

                let mut input = String::new();
                io::stdin()
                    .read_line(&mut input)
                    .map_err(IiError::IoError)?;
                let input = input.trim().to_lowercase();
                if input != "y" && input != "yes" {
                    eprintln!("Repository addition cancelled by user.");
                    return Err(IiError::AbortedByUser);
                }
            }

            // Create spinner for network operations
            let spinner =
                Spinner::start_with_options("Configuring repository...", config.spinner_options());

            // Auto-detect .repo file for RPM repos
            let mut auto_detected_key = None;
            if repo_type == RepoTypeArg::Rpm && url.ends_with(".repo") {
                spinner.set_message("Detecting .repo file...");
                if verbose {
                    println!(
                        "Detected .repo file URL, attempting to extract repository information..."
                    );
                }
                match extract_repo_info_from_url_sync(&url) {
                    Ok((baseurl, gpgkey)) => {
                        if verbose {
                            println!("Extracted baseurl: {}", baseurl);
                            if let Some(ref key) = gpgkey {
                                println!("Extracted GPG key URL: {}", key);
                            }
                        }
                        url = baseurl;
                        auto_detected_key = gpgkey;
                    }
                    Err(e) => {
                        eprintln!("Warning: Failed to parse .repo file: {}", e);
                        eprintln!("Falling back to using the URL directly.");
                        // Continue with original URL
                    }
                }
            }

            // Use auto-detected key if available and no manual key was specified
            if auto_detected_key.is_some() && key_url.is_none() {
                key_url = auto_detected_key;
            }

            // Handle extra positional arguments for DEB repos
            if !extra_args.is_empty() {
                match repo_type {
                    RepoTypeArg::Deb => {
                        // First extra arg is dist, second is component
                        if !extra_args.is_empty() {
                            if dist.is_some() {
                                return Err(IiError::ConfigParseError(format!(
                                    "Cannot specify both positional dist ('{}') and --dist flag",
                                    extra_args[0]
                                )));
                            }
                            dist = Some(extra_args[0].clone());
                        }
                        if extra_args.len() >= 2 {
                            if component.is_some() {
                                return Err(IiError::ConfigParseError(
                                    format!("Cannot specify both positional component ('{}') and --component flag", extra_args[1])
                                ));
                            }
                            component = Some(extra_args[1].clone());
                        }
                        if extra_args.len() > 2 {
                            return Err(IiError::ConfigParseError(
                                format!("Too many arguments. Expected at most 2 extra arguments for DEB repos (dist, component), got {}", extra_args.len())
                            ));
                        }
                    }
                    RepoTypeArg::Rpm | RepoTypeArg::Tarball => {
                        return Err(IiError::ConfigParseError(
                            format!("Extra positional arguments are only supported for DEB repos, not for {:?} repos", repo_type)
                        ));
                    }
                }
            }

            let repo_type = match repo_type {
                RepoTypeArg::Deb => {
                    let dist_value = dist.clone().unwrap_or_else(|| "jammy".to_string());

                    // Try to auto-detect GPG key if not manually specified
                    if key_url.is_none() {
                        spinner.set_message("Auto-detecting GPG key...");
                        if verbose {
                            println!(
                                "Attempting to auto-detect GPG key from DEB repository metadata..."
                            );
                        }

                        // Check for InRelease or Release.gpg signature
                        if has_deb_signature(&url, &dist_value).await {
                            if verbose {
                                println!(
                                    "Found signed Release/InRelease file, searching for GPG key..."
                                );
                            }
                            if let Some(detected_key) = try_find_deb_key(&url, &dist_value).await {
                                key_url = Some(detected_key);
                                if verbose {
                                    println!(
                                        "Auto-detected GPG key: {}",
                                        key_url.as_ref().unwrap()
                                    );
                                }
                            }
                        }
                    }

                    // Error if no key found and neither --key-url nor --no-key is specified
                    if key_url.is_none() && !no_key {
                        return Err(IiError::KeyDetectionFailed {
                            name: name.clone(),
                            repo_type: "deb".to_string(),
                            base_url: url.clone(),
                        });
                    }

                    // Show warning if --no-key is used
                    if no_key {
                        eprintln!("WARNING: Adding repository without GPG key verification!");
                        eprintln!("   This is a SECURITY RISK - packages from this repository will not be verified.");
                        eprintln!("   Only use this for trusted repositories or testing purposes.");
                    }

                    // Download GPG key if key_url is provided (manual or auto-detected)
                    if let Some(key_url_value) = &key_url {
                        spinner
                            .set_message(format!("Downloading GPG key from {}...", key_url_value));
                        match gpg::download_key(key_url_value, &name).await {
                            Ok(key_path) => {
                                println!("GPG key saved to: {:?}", key_path);
                            }
                            Err(e) => {
                                eprintln!("Warning: Failed to download GPG key: {}", e);
                                eprintln!("The repository will be added, but signature verification may not work.");
                            }
                        }
                    }

                    RepoType::Deb {
                        dist: dist_value,
                        component: component.unwrap_or_else(|| "main".to_string()),
                        key_url,
                    }
                }
                RepoTypeArg::Rpm => {
                    // Try to auto-detect GPG key if not manually specified
                    if key_url.is_none() {
                        spinner.set_message("Auto-detecting GPG key...");
                        if verbose {
                            println!(
                                "Attempting to auto-detect GPG key from repository metadata..."
                            );
                        }

                        // Check for repomd.xml signature
                        tracing::info!("Checking for repomd.xml.asc signature at: {}", url);
                        let has_sig = has_repomd_signature(&url).await;
                        tracing::info!("repomd.xml.asc signature found: {}", has_sig);

                        if has_sig {
                            if verbose {
                                println!(
                                    "Found repomd.xml.asc signature, searching for GPG key..."
                                );
                            }
                            if let Some(detected_key) = try_find_rpm_key(&url).await {
                                key_url = Some(detected_key);
                                if verbose {
                                    println!(
                                        "Auto-detected GPG key: {}",
                                        key_url.as_ref().unwrap()
                                    );
                                }
                            } else {
                                tracing::warn!("repomd.xml.asc signature found, but no GPG key could be located");
                            }
                        } else {
                            tracing::warn!(
                                "No repomd.xml.asc signature found - will not search for GPG key"
                            );
                        }
                    }

                    // Error if no key found and neither --key-url nor --no-key is specified
                    if key_url.is_none() && !no_key {
                        return Err(IiError::KeyDetectionFailed {
                            name: name.clone(),
                            repo_type: "rpm".to_string(),
                            base_url: url.clone(),
                        });
                    }

                    // Show warning if --no-key is used
                    if no_key {
                        eprintln!("WARNING: Adding repository without GPG key verification!");
                        eprintln!("   This is a SECURITY RISK - packages from this repository will not be verified.");
                        eprintln!("   Only use this for trusted repositories or testing purposes.");
                    }

                    // Download GPG key if key_url is provided (manual or auto-detected)
                    if let Some(key_url_value) = &key_url {
                        spinner
                            .set_message(format!("Downloading GPG key from {}...", key_url_value));
                        match gpg::download_key(key_url_value, &name).await {
                            Ok(key_path) => {
                                println!("GPG key saved to: {:?}", key_path);
                            }
                            Err(e) => {
                                eprintln!("Warning: Failed to download GPG key: {}", e);
                                eprintln!("The repository will be added, but signature verification may not work.");
                            }
                        }
                    }

                    RepoType::Rpm { key_url }
                }
                RepoTypeArg::Tarball => RepoType::Tarball {
                    archive_type: archive_type.unwrap_or_else(|| "tar.gz".to_string()),
                    install_path: install_path.unwrap_or_else(|| "/usr/local".to_string()),
                },
            };

            // Finish spinner
            spinner.success("Repository configured successfully");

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
        RepoAction::Sync => {
            return cmd_repo_sync(app_state).await;
        }
        RepoAction::Status => {
            return cmd_repo_status(app_state).await;
        }
    }

    Ok(())
}

/// Synchronize repositories between config and database
async fn cmd_repo_sync(app_state: &AppState) -> Result<()> {
    let config = &app_state.config;

    // Use the database connection from AppState
    let report = app_state.with_db(|db| ConfigSync::sync_all(config, db))?;

    // Print report
    print_sync_report(&report);

    Ok(())
}

/// Show drift status between config and database
async fn cmd_repo_status(app_state: &AppState) -> Result<()> {
    let config = &app_state.config;

    // Use the database connection from AppState
    let report = app_state.with_db(|db| ConfigSync::detect_drift(config, db))?;

    // Print report
    print_drift_report(&report);

    Ok(())
}

/// Print a sync report to the console
fn print_sync_report(report: &SyncReport) {
    if report.is_empty() {
        println!("No changes needed. Repositories are in sync.");
        return;
    }

    println!("Repository Synchronization Report");
    println!("==================================");

    if !report.added.is_empty() {
        println!("\nAdded repositories:");
        for name in &report.added {
            println!("  + {}", name);
        }
    }

    if !report.updated.is_empty() {
        println!("\nUpdated repositories:");
        for name in &report.updated {
            println!("  ~ {}", name);
        }
    }

    if !report.removed.is_empty() {
        println!("\nRemoved repositories:");
        for name in &report.removed {
            println!("  - {}", name);
        }
    }

    if !report.orphaned.is_empty() {
        println!("\nOrphaned repositories (marked for cleanup):");
        for name in &report.orphaned {
            println!("  ! {} (has installed packages)", name);
        }
    }

    println!();
}

/// Print a drift report to the console
fn print_drift_report(report: &DriftReport) {
    if !report.has_drift() {
        println!("No drift detected. Config and database are in sync.");
        return;
    }

    println!("Configuration Drift Detected");
    println!("============================");

    if !report.config_only.is_empty() {
        println!("\nRepositories in config but not in database:");
        for name in &report.config_only {
            println!("  + {} (will be added on sync)", name);
        }
    }

    if !report.db_only.is_empty() {
        println!("\nRepositories in database but not in config:");
        for name in &report.db_only {
            println!("  - {} (will be removed/marked orphaned on sync)", name);
        }
    }

    if !report.modified.is_empty() {
        println!("\nRepositories with different fields:");
        for (name, fields) in &report.modified {
            println!("  ~ {} (changed: {})", name, fields.join(", "));
        }
    }

    println!("\nRun 'ii repo sync' to synchronize.");
}

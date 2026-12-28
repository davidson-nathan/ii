//! Repository management command handler

use crate::app::AppState;
use crate::backends::cross::rpm::parser::extract_repo_info_from_url;
use crate::backends::cross::{
    has_deb_signature, has_repomd_signature, try_find_deb_key, try_find_rpm_key,
};
use crate::cli::output::Output;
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
    let out = Output::new();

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

            if repo_type == RepoTypeArg::Deb
                && dist.as_deref().is_none_or(|value| value.trim().is_empty())
            {
                return Err(IiError::ConfigParseError(
                    "DEB repositories require a distribution. Specify --dist <DIST> or a positional distribution.".into()
                ));
            }

            // Check if repository already exists FIRST (before any network operations)
            if config.repo_exists(&name) {
                out.error(format!("Repository '{}' already exists!", name));
                out.print("Existing repository will be overwritten with the new configuration.");
                out.blank();
                print!("Do you want to continue? [y/N]: ");
                io::stdout().flush().map_err(IiError::IoError)?;

                let mut input = String::new();
                io::stdin()
                    .read_line(&mut input)
                    .map_err(IiError::IoError)?;
                let input = input.trim().to_lowercase();
                if input != "y" && input != "yes" {
                    out.error("Repository addition cancelled by user.");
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
                    out.print(
                        "Detected .repo file URL, attempting to extract repository information...",
                    );
                }
                // Await async extractor: cmd_repo already runs on the tokio runtime.
                // Do not call *_sync helpers here (Handle::block_on panics inside runtime).
                match extract_repo_info_from_url(&url).await {
                    Ok((baseurl, gpgkey)) => {
                        if verbose {
                            out.print(format!("Extracted baseurl: {}", baseurl));
                            if let Some(ref key) = gpgkey {
                                out.print(format!("Extracted GPG key URL: {}", key));
                            }
                        }
                        url = baseurl;
                        auto_detected_key = gpgkey;
                    }
                    Err(e) => {
                        out.warning(format!("Failed to parse .repo file: {}", e));
                        out.print("Falling back to using the URL directly.");
                        // Continue with original URL
                    }
                }
            }

            // Use auto-detected key if available and no manual key was specified
            if auto_detected_key.is_some() && key_url.is_none() {
                key_url = auto_detected_key;
            }

            let repo_type = match repo_type {
                RepoTypeArg::Deb => {
                    let dist_value = dist.clone().filter(|value| !value.trim().is_empty()).ok_or_else(|| {
                        IiError::ConfigParseError(
                            "DEB repositories require a distribution. Specify --dist <DIST> or a positional distribution.".into()
                        )
                    })?;

                    // Try to auto-detect GPG key if not manually specified
                    if key_url.is_none() {
                        spinner.set_message("Auto-detecting GPG key...");
                        if verbose {
                            out.print(
                                "Attempting to auto-detect GPG key from DEB repository metadata...",
                            );
                        }

                        // Check for InRelease or Release.gpg signature
                        if has_deb_signature(&url, &dist_value).await {
                            if verbose {
                                out.print(
                                    "Found signed Release/InRelease file, searching for GPG key...",
                                );
                            }
                            if let Some(detected_key) = try_find_deb_key(&url, &dist_value).await {
                                key_url = Some(detected_key);
                                if verbose {
                                    out.print(format!(
                                        "Auto-detected GPG key: {}",
                                        key_url.as_ref().unwrap()
                                    ));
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
                        out.warning("Adding repository without GPG key verification!");
                        out.warning("   This is a SECURITY RISK - packages from this repository will not be verified.");
                        out.warning(
                            "   Only use this for trusted repositories or testing purposes.",
                        );
                    }

                    // Download GPG key if key_url is provided (manual or auto-detected)
                    if let Some(key_url_value) = &key_url {
                        spinner
                            .set_message(format!("Downloading GPG key from {}...", key_url_value));
                        match gpg::download_key_to(key_url_value, &name, &config.keyrings_dir).await
                        {
                            Ok(key_path) => {
                                out.print(format!("GPG key saved to: {:?}", key_path));
                            }
                            Err(e) => {
                                out.warning(format!("Failed to download GPG key: {}", e));
                                out.print("The repository will be added, but signature verification may not work.");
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
                            out.print(
                                "Attempting to auto-detect GPG key from repository metadata...",
                            );
                        }

                        // Check for repomd.xml signature
                        tracing::info!("Checking for repomd.xml.asc signature at: {}", url);
                        let has_sig = has_repomd_signature(&url).await;
                        tracing::info!("repomd.xml.asc signature found: {}", has_sig);

                        if has_sig {
                            if verbose {
                                out.print(
                                    "Found repomd.xml.asc signature, searching for GPG key...",
                                );
                            }
                            if let Some(detected_key) = try_find_rpm_key(&url).await {
                                key_url = Some(detected_key);
                                if verbose {
                                    out.print(format!(
                                        "Auto-detected GPG key: {}",
                                        key_url.as_ref().unwrap()
                                    ));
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
                        out.warning("Adding repository without GPG key verification!");
                        out.warning("   This is a SECURITY RISK - packages from this repository will not be verified.");
                        out.warning(
                            "   Only use this for trusted repositories or testing purposes.",
                        );
                    }

                    // Download GPG key if key_url is provided (manual or auto-detected)
                    if let Some(key_url_value) = &key_url {
                        spinner
                            .set_message(format!("Downloading GPG key from {}...", key_url_value));
                        match gpg::download_key_to(key_url_value, &name, &config.keyrings_dir).await
                        {
                            Ok(key_path) => {
                                out.print(format!("GPG key saved to: {:?}", key_path));
                            }
                            Err(e) => {
                                out.warning(format!("Failed to download GPG key: {}", e));
                                out.print("The repository will be added, but signature verification may not work.");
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

            // Sync and enable repository in database
            let repo_name = name.clone();
            let enable_result = app_state.with_db(|db| -> crate::core::errors::Result<()> {
                use crate::core::dal::repository::RepositoryManager;
                use crate::core::dal::sync::ConfigSync;

                let repo_mgr = RepositoryManager::new(db);

                // Sync to add to database
                ConfigSync::sync_repository(config, db, &repo_name)?;

                // Enable the repository
                repo_mgr.enable_repository(&repo_name)?;

                Ok(())
            });

            match enable_result {
                Ok(_) => {
                    out.print(format!("Repository '{}' enabled and ready to use", name));
                }
                Err(e) => {
                    return Err(IiError::OperationFailed {
                        operation: "Enable repository".into(), target: name.clone(),
                        detail: format!("Configuration was added but database synchronization failed: {e}. Run ii repo sync to retry."),
                    });
                }
            }

            tracing::info!("Added repository: {}", name);
        }
        RepoAction::List { json } => {
            return cmd_repo_list(app_state, json).await;
        }
        RepoAction::Remove { name } => {
            config.remove_repo(&name)?;
            out.success(format!("Removed repository: {name}"));
            tracing::info!("Removed repository: {}", name);
        }
        RepoAction::Search { package } => {
            return super::search::cmd_search(app_state, &package, true, false, false).await;
        }
        RepoAction::Sync => {
            return cmd_repo_sync(app_state).await;
        }
        RepoAction::Status { json } => {
            return cmd_repo_status(app_state, json).await;
        }
        RepoAction::Prune => {
            let removed = app_state.with_db(ConfigSync::cleanup_orphans)?;
            let out = Output::new();
            if removed.is_empty() {
                out.print("No orphaned repositories to prune.");
            } else {
                out.success(format!("Pruned {} orphaned repository(ies)", removed.len()));
                for name in removed {
                    out.print(format!("  - {}", name));
                }
            }
        }
    }

    Ok(())
}

/// List configured repositories.
async fn cmd_repo_list(app_state: &AppState, json: bool) -> Result<()> {
    let repos = app_state.repository_service.list()?;
    if json {
        #[derive(serde::Serialize)]
        struct RepoJson {
            schema_version: u32,
            repositories: Vec<RepoEntryJson>,
        }
        #[derive(serde::Serialize)]
        struct RepoEntryJson {
            name: String,
            repo_type: String,
            enabled: bool,
            url: String,
        }
        let payload = RepoJson {
            schema_version: 1,
            repositories: repos
                .iter()
                .map(|r| RepoEntryJson {
                    name: r.name.clone(),
                    repo_type: r.repo_type.clone(),
                    enabled: r.enabled,
                    url: r.url.clone(),
                })
                .collect(),
        };
        let mut out = Output::new();
        out.set_style(crate::cli::output::OutputStyle::Json);
        out.print(serde_json::to_string_pretty(&payload).map_err(IiError::JsonError)?);
        return Ok(());
    }

    let out = Output::new();
    out.header("Repositories");
    if repos.is_empty() {
        out.print("No repositories configured.");
        return Ok(());
    }
    if out.style() == crate::cli::output::OutputStyle::Polished {
        use crate::cli::output::{CellColor, Row, Table};
        let mut table = Table::new()
            .add_column("Repository", 16)
            .add_column("Type", 10)
            .add_column("State", 10)
            .add_column("URL", 30);
        for repo in repos {
            let (state, color) = if repo.enabled {
                ("enabled", CellColor::Green)
            } else {
                ("disabled", CellColor::Dim)
            };
            table = table.add_row(
                Row::new()
                    .cell_with_color(repo.name.to_string(), CellColor::Bold)
                    .cell(repo.repo_type.to_string())
                    .cell_with_color(state, color)
                    .cell(repo.url.to_string()),
            );
        }
        out.table(&table);
        return Ok(());
    }
    for repo in repos {
        out.print(format!(
            "{}  {}  {}  {}",
            repo.name,
            repo.repo_type,
            if repo.enabled { "enabled" } else { "disabled" },
            repo.url
        ));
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
async fn cmd_repo_status(app_state: &AppState, json: bool) -> Result<()> {
    let config = &app_state.config;

    // Use the database connection from AppState
    let report = app_state.with_db(|db| ConfigSync::detect_drift(config, db))?;

    if json {
        #[derive(serde::Serialize)]
        struct DriftJson {
            schema_version: u32,
            config_only: Vec<String>,
            db_only: Vec<String>,
            modified: Vec<(String, Vec<String>)>,
            has_drift: bool,
        }
        let payload = DriftJson {
            schema_version: 1,
            config_only: report.config_only.clone(),
            db_only: report.db_only.clone(),
            modified: report.modified.clone(),
            has_drift: report.has_drift(),
        };
        let mut out = Output::new();
        out.set_style(crate::cli::output::OutputStyle::Json);
        out.print(serde_json::to_string_pretty(&payload).map_err(IiError::JsonError)?);
        return Ok(());
    }

    // Print report
    print_drift_report(&report);

    Ok(())
}

/// Print a sync report to the console
fn print_sync_report(report: &SyncReport) {
    let out = Output::new();

    if report.is_empty() {
        out.print("No changes needed. Repositories are in sync.");
        return;
    }

    out.header("Repository Synchronization Report");

    if !report.added.is_empty() {
        out.print("");
        out.subheader("Added repositories:");
        for name in &report.added {
            out.print(format!("  + {}", name));
        }
    }

    if !report.updated.is_empty() {
        out.print("");
        out.subheader("Updated repositories:");
        for name in &report.updated {
            out.print(format!("  ~ {}", name));
        }
    }

    if !report.removed.is_empty() {
        out.print("");
        out.subheader("Removed repositories:");
        for name in &report.removed {
            out.print(format!("  - {}", name));
        }
    }

    if !report.orphaned.is_empty() {
        out.print("");
        out.subheader("Orphaned repositories (marked for cleanup):");
        for name in &report.orphaned {
            out.print(format!("  ! {} (has installed packages)", name));
        }
    }

    out.blank();
}

/// Print a drift report to the console
fn print_drift_report(report: &DriftReport) {
    let out = Output::new();

    if !report.has_drift() {
        out.print("No drift detected. Config and database are in sync.");
        return;
    }

    out.header("Configuration Drift Detected");

    if !report.config_only.is_empty() {
        out.print("");
        out.subheader("Repositories in config but not in database:");
        for name in &report.config_only {
            out.print(format!("  + {} (will be added on sync)", name));
        }
    }

    if !report.db_only.is_empty() {
        out.print("");
        out.subheader("Repositories in database but not in config:");
        for name in &report.db_only {
            out.print(format!(
                "  - {} (will be removed/marked orphaned on sync)",
                name
            ));
        }
    }

    if !report.modified.is_empty() {
        out.print("");
        out.subheader("Repositories with different fields:");
        for (name, fields) in &report.modified {
            out.print(format!("  ~ {} (changed: {})", name, fields.join(", ")));
        }
    }

    out.print("");
    out.print("Run 'ii repo sync' to synchronize.");
}

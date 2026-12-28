use clap::{CommandFactory, FromArgMatches};
use ii::app::{get_app_state, AppState};
use ii::cli::commands::{
    cmd_build, cmd_cleanup, cmd_config, cmd_customize, cmd_fix_locks, cmd_history,
    cmd_history_show, cmd_info, cmd_install, cmd_language, cmd_list, cmd_purge, cmd_redo,
    cmd_refresh, cmd_remove, cmd_repo, cmd_run, cmd_search, cmd_self_uninstall, cmd_status,
    cmd_undo, cmd_update, cmd_worker,
};
use ii::cli::completions::{install_tlsh_completion, validate_workspace_shell};
use ii::cli::output::{self, Output};
use ii::cli::theme::{ThemeConfig, ThemeName};
use ii::cli::user_messages::ErrorReporter;
use ii::cli::RuntimeOverrides;
use ii::infra::progress::animations::{LoadingAnimation, LoadingAnimator};
use ii::{Cli, Commands, Config, ConfigMode, History, IiError, PackageManagerExecutor, Result};
use tracing_subscriber::prelude::*;

// Version module - auto-generated from git tags at build time
mod ii_version;

// Version from generated module (set at build time via git tags)
use crate::ii_version::VERSION;

/// Safely check if the current process is running as root (effective user ID 0)
fn is_running_as_root() -> bool {
    ii::security::Security::is_root()
}

/// Determine the configuration mode based on runtime overrides and privileges
fn determine_config_mode(overrides: &RuntimeOverrides) -> Result<ConfigMode> {
    if overrides.system && overrides.user {
        return Err(IiError::ConfigParseError(
            "Cannot specify both --system and --user flags".to_string(),
        ));
    }

    if overrides.system {
        return Ok(ConfigMode::System);
    }

    if overrides.user {
        return Ok(ConfigMode::User);
    }

    let is_root = is_running_as_root();
    if is_root {
        Ok(ConfigMode::System)
    } else {
        Ok(ConfigMode::User)
    }
}

/// Initialize logging with file and console output
fn init_logging(config: &Config, verbose: bool, debug: bool) -> Result<()> {
    let log_file = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&config.log_path)
        .map_err(IiError::IoError)?;

    let log_level = if debug {
        tracing_subscriber::filter::LevelFilter::DEBUG
    } else if verbose {
        tracing_subscriber::filter::LevelFilter::INFO
    } else {
        tracing_subscriber::filter::LevelFilter::WARN
    };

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

/// Test loading animations and greeting output
fn cmd_test(animation: Option<&str>, process: &str, name: Option<&str>, verbose: bool) {
    use std::io;
    let mut stdout = io::stdout();

    let animation = animation
        .and_then(|value| value.parse::<LoadingAnimation>().ok())
        .unwrap_or(LoadingAnimation::Random);
    let animator = LoadingAnimator::new(animation);
    animator.show(&mut stdout, &format!("Test: {} process", process), 3);

    let out = Output::new();
    if let Some(name) = name {
        out.print(format!("Hello, {}!", name));
    } else {
        out.print("Hello, world!");
    }

    if verbose {
        out.normal("Verbose mode enabled.");
        out.normal(format!("Process type: {}", process));
    }
}

/// Main entry point for ii
fn main() {
    // Used by the installer only after checking the archive against its embedded pin.
    let raw: Vec<_> = std::env::args_os().collect();
    if raw.get(1).is_some_and(|v| v == "__verify-release") {
        let result = (|| -> std::result::Result<(), String> {
            if raw.len() != 7 {
                return Err("Invalid verification arguments".into());
            }
            let tag = raw[2].to_str().ok_or("Invalid tag")?;
            let manifest = std::fs::read(&raw[3]).map_err(|e| e.to_string())?;
            let signature = std::fs::read(&raw[4]).map_err(|e| e.to_string())?;
            ii::release_verify::verify_manifest(tag, &manifest, &signature)?;
            let manifest = std::str::from_utf8(&manifest).map_err(|e| e.to_string())?;
            let asset = raw[5].to_str().ok_or("Invalid asset")?;
            let expected = ii::release_verify::checksum(manifest, asset)?;
            if raw[6].to_str() != Some(expected.as_str()) {
                return Err("Signed checksum differs from bootstrap pin".into());
            }
            Ok(())
        })();
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    let args = ii::cli::shortcuts::expand_args(std::env::args_os());
    let mut command = Cli::command();
    let no_color = args
        .iter()
        .take_while(|arg| *arg != "--")
        .any(|arg| arg == "--no-color");
    if no_color {
        command = command.color(clap::ColorChoice::Never);
    }
    let root_help = command.clone().render_long_help().to_string();
    let mut matches = match command.try_get_matches_from(args) {
        Ok(matches) => matches,
        Err(error) => {
            if !no_color
                && error.kind() == clap::error::ErrorKind::DisplayHelp
                && error.to_string() == root_help
            {
                ii::cli::logo::show();
            }
            error.exit();
        }
    };
    let cli = Cli::from_arg_matches_mut(&mut matches).unwrap_or_else(|err| err.exit());
    let command = command_name(cli.command.as_ref());
    if let Err(error) = run(cli) {
        ErrorReporter::show_error_for_command(&error, command);
        std::process::exit(error.exit_code());
    }
}

/// Run the CLI after argument parsing so every returned top-level error is
/// rendered through ErrorReporter instead of Rust's default termination text.
fn validate_dry_run_command(command: Option<&Commands>, dry_run: bool) -> Result<()> {
    // Commands without a dry-run implementation must never execute under this flag.
    if dry_run
        && matches!(
            command,
            Some(
                Commands::Run { .. }
                    | Commands::SelfRegister { .. }
                    | Commands::Build { .. }
                    | Commands::Undo { .. }
                    | Commands::Redo { .. }
                    | Commands::Config {
                        action: ii::cli::ConfigAction::Set { .. } | ii::cli::ConfigAction::Edit
                    }
                    | Commands::Customize {
                        action: ii::cli::CustomizeAction::Set { .. }
                            | ii::cli::CustomizeAction::Edit { .. }
                            | ii::cli::CustomizeAction::Delete { .. }
                    }
                    | Commands::Repo {
                        action: ii::cli::RepoAction::Add { .. }
                            | ii::cli::RepoAction::Remove { .. }
                            | ii::cli::RepoAction::Sync
                            | ii::cli::RepoAction::Prune
                    }
                    | Commands::Key {
                        action: ii::cli::KeyAction::Remove { .. }
                    }
            )
        )
    {
        return Err(IiError::UnsupportedOperation(
            "This command does not support --dry-run; no changes were made.".into(),
        ));
    }
    Ok(())
}

fn run(mut cli: Cli) -> Result<()> {
    ii::cli::selectors::normalize_command(&mut cli.command)?;
    let overrides = RuntimeOverrides::from_cli(&cli)?;
    validate_dry_run_command(cli.command.as_ref(), overrides.dry_run)?;
    if let Some(Commands::Update {
        packages,
        all,
        checksum,
        insecure,
        ..
    }) = &cli.command
    {
        ii::cli::commands::update::validate_update(
            packages,
            *all,
            false,
            checksum.as_deref(),
            *insecure,
        )?;
    }
    let verbosity = overrides.verbosity();
    ii::infra::terminal::set_progress_enabled(!overrides.no_progress && !cli.quiet);
    output::init(verbosity);
    if let Some(style) = overrides.output_style {
        output::set_style(style);
    }
    if overrides.no_color {
        output::configure(verbosity, false, output::current_style());
    }

    if let Some(Commands::Features { json }) = cli.command.as_ref() {
        return ii::cli::features::show(*json, overrides.user, overrides.system);
    }

    let mode = determine_config_mode(&overrides)?;
    let mut db_config = Config::with_mode(mode)?;
    if let Some(Commands::Trust { action }) = cli.command {
        db_config.set_dry_run(overrides.dry_run);
        return ii::infra::trust::run(&db_config, action, overrides.yes, overrides.non_interactive);
    }
    let root = db_config.root_dir.clone();
    let default = db_config.db_path.clone();
    let registry_only = matches!(
        cli.command.as_ref(),
        Some(Commands::Db {
            action: ii::cli::DbAction::List { .. }
                | ii::cli::DbAction::Use { .. }
                | ii::cli::DbAction::Add { .. }
                | ii::cli::DbAction::Create { .. }
                | ii::cli::DbAction::Restore { .. }
                | ii::cli::DbAction::Upgrade { all: true, .. }
        })
    );
    let selected = if registry_only {
        default.clone()
    } else {
        ii::core::db::management::resolve(&root, &default, cli.database.as_deref())?
    };
    if let Some(Commands::Db { action }) = cli.command.as_ref() {
        if matches!(action, ii::cli::DbAction::Downgrade { dry_run: false, .. })
            && !overrides.dry_run
            && (overrides.non_interactive || overrides.yes)
        {
            return Err(IiError::InvalidOperation("Database downgrade requires two interactive confirmations; remove -y and --non-interactive".into()));
        }
        return ii::core::db::management::run(
            action,
            &root,
            &selected,
            &default,
            cli.database.as_deref(),
            overrides.dry_run,
        );
    }
    // Propagate the selected path to worker processes as well.
    std::env::set_var("II_DATABASE_PATH", &selected);

    match cli.command.as_ref() {
        Some(Commands::Update {
            packages, insecure, ..
        }) if packages.len() == 1
            && packages[0] == "ii"
            && ii::self_manage::native_package()?.is_none() =>
        {
            if *insecure {
                return Err(IiError::ValidationError(
                    "Official ii updates always require verification".into(),
                ));
            }
            let rt = tokio::runtime::Runtime::new().map_err(|e| IiError::Unknown(e.to_string()))?;
            return rt.block_on(ii::self_manage::update_for_all(
                VERSION,
                false,
                overrides.dry_run,
                cli.non_interactive,
            ));
        }
        Some(Commands::Outdated { packages, .. })
            if packages.len() == 1
                && packages[0] == "ii"
                && ii::self_manage::native_package()?.is_none() =>
        {
            let rt = tokio::runtime::Runtime::new().map_err(|e| IiError::Unknown(e.to_string()))?;
            return rt.block_on(ii::self_manage::update(VERSION, true, overrides.dry_run));
        }
        Some(Commands::SelfInfo { json }) => return ii::self_manage::info(VERSION, *json),
        Some(Commands::SelfRegister {
            release,
            with_assets,
        }) => return ii::self_manage::register(release, *with_assets),
        Some(Commands::SelfUninstall { yes, purge }) => {
            return ii::self_manage::uninstall(*yes, overrides.dry_run, *purge)
        }
        Some(Commands::SelfRollback { yes }) => {
            return ii::self_manage::rollback(*yes, overrides.dry_run)
        }
        _ => {}
    }

    // Bare invocation: print help and exit successfully without mutation.
    if cli.command.is_none() {
        return ii::cli::print_root_help();
    }

    if let Some(Commands::Completions {
        shell,
        workspace,
        force,
    }) = cli.command.as_ref()
    {
        if let Some(workspace) = workspace {
            validate_workspace_shell(*shell)?;
            let installed = install_tlsh_completion(workspace, shell.asset().as_bytes(), *force)?;
            let out = Output::new();
            let action = if installed.changed {
                "Installed"
            } else {
                "Already current"
            };
            out.normal(format!(
                "{action} tlsh completion: {}",
                installed.path.display()
            ));
            out.normal("Configure alias ii with completion: \"completions/ii.tlps\"");
        } else {
            print!("{}", shell.asset());
        }
        return Ok(());
    }

    if let Some(Commands::Test {
        animation,
        process,
        name,
    }) = cli.command.as_ref()
    {
        cmd_test(
            animation.as_deref(),
            process,
            name.as_deref(),
            overrides.verbose,
        );
        return Ok(());
    }

    // Config check can run without full app initialization when requested early.
    if matches!(
        cli.command,
        Some(Commands::Config {
            action: ii::cli::ConfigAction::Check
        })
    ) {
        let mode = determine_config_mode(&overrides)?;
        let config = Config::with_mode(mode)?;
        return cmd_config(&config, ii::cli::ConfigAction::Check);
    }

    let rt = tokio::runtime::Runtime::new()
        .map_err(|e| IiError::Unknown(format!("Failed to create tokio runtime: {}", e)))?;

    let language_command = matches!(cli.command, Some(Commands::Lang { .. }))
        || matches!(&cli.command, Some(Commands::Install { packages, .. } | Commands::Remove { packages, .. } | Commands::Update { packages, .. } | Commands::Outdated { packages, .. }) if packages.iter().any(|p| p.starts_with("lang:")));
    let config_mode = if language_command && !overrides.system {
        ConfigMode::User
    } else {
        determine_config_mode(&overrides)?
    };

    let update_or_cleanup = matches!(
        cli.command,
        Some(Commands::Update { .. } | Commands::Outdated { .. } | Commands::Cleanup { .. })
    );
    let mut preview_config = Config::with_mode(config_mode)?;
    if update_or_cleanup {
        preview_config.load_main_config()?;
    }
    let preview = update_or_cleanup
        && (overrides.dry_run
            || preview_config.dry_run()
            || matches!(cli.command, Some(Commands::Outdated { .. })));
    let preview_dir = if preview {
        Some(tempfile::tempdir()?)
    } else {
        None
    };
    let mut app_state = if let Some(directory) = &preview_dir {
        ii::app::initialize_preview(preview_config, directory.path())?
    } else {
        match config_mode {
            ConfigMode::System => match get_app_state_with_mode(ConfigMode::System) {
                Ok(state) => {
                    tracing::info!("Using system-wide configuration");
                    state
                }
                Err(e) if language_command => return Err(e),
                Err(e) => {
                    tracing::warn!(
                    "System configuration not accessible ({}), falling back to user configuration",
                    e
                );
                    get_app_state()?
                }
            },
            ConfigMode::User => {
                tracing::info!("Using user-local configuration");
                get_app_state()?
            }
        }
    };

    app_state.config.apply_cache_cli_overrides(
        overrides.cache_dir.clone(),
        if overrides.no_auto_cleanup {
            Some(false)
        } else {
            None
        },
        overrides.cache_threshold.as_deref(),
    )?;
    app_state.config.rate_limiter = std::sync::Arc::new(
        ii::infra::rate_limit::RateLimiter::with_config(ii::infra::rate_limit::RateLimiterConfig {
            max_concurrent: overrides.concurrent,
            ..Default::default()
        }),
    );
    app_state
        .config
        .apply_output_style_cli_override(overrides.output_style);

    // Apply dry-run override into mutable config before workflows read it.
    if overrides.dry_run {
        app_state.config.set_dry_run(true);
    }
    validate_dry_run_command(cli.command.as_ref(), app_state.config.dry_run())?;
    if let Some(
        Commands::Install {
            insecure,
            checksum,
            packages,
            ..
        }
        | Commands::Update {
            insecure,
            checksum,
            packages,
            ..
        },
    ) = cli.command.as_ref()
    {
        if checksum.is_some() && packages.len() > 1 {
            return Err(IiError::ValidationError(
                "--checksum requires a single target".into(),
            ));
        }
        if checksum.is_some() && matches!(cli.command, Some(Commands::Update { all: true, .. })) {
            return Err(IiError::ValidationError(
                "--checksum cannot be used with all:".into(),
            ));
        }
        app_state.config.verification = ii::infra::verification::VerificationOptions {
            insecure: *insecure,
            checksum: checksum.clone(),
        };
    }

    let config = &app_state.config;

    if !preview {
        init_logging(config, overrides.verbose, overrides.debug)?;
    }
    let debug_log_path = if preview {
        None
    } else {
        ii::infra::debug::init(
            config,
            overrides.debug || overrides.debug_log.is_some(),
            overrides.debug_log.as_deref(),
        )
    };

    let selected_theme = if let Some(theme) = overrides.theme.as_deref() {
        theme
            .parse::<ThemeName>()
            .map_err(IiError::ConfigParseError)?
    } else {
        config.theme()
    };
    let output_theme = ThemeConfig::load(selected_theme);
    let use_colors = if overrides.no_color {
        false
    } else {
        ii::infra::terminal::stdout_is_terminal() && ThemeConfig::should_use_colors()
    };
    let selected_output_style = config.output_style();
    output::configure_with_theme(verbosity, use_colors, selected_output_style, output_theme);

    tracing::info!("ii v{} starting", VERSION);
    tracing::info!("Loading animation: {}", config.loading_animation());
    tracing::info!("Configuration mode: {:?}", config.mode);
    tracing::info!("CLI output theme: {}", selected_theme);
    tracing::info!("CLI output style: {}", selected_output_style);
    tracing::info!("Concurrent downloads: {}", overrides.concurrent);

    let out = Output::with_verbosity(verbosity);
    if overrides.verbose {
        out.normal("Verbose mode enabled.");
    }
    if let Some(path) = debug_log_path {
        out.normal(format!("Debug log enabled: {}", path.display()));
        ii::infra::debug::log("main", &format!("debug_log_path={}", path.display()));
    }

    if overrides.dry_run {
        out.normal("Dry run mode enabled - commands will not be executed.");
    }

    let mut history = History::new(&config.db_path)?;
    history.init()?;

    // Recovery is side-effecting (restores files, removes stale journals), so
    // only run it for commands that can mutate state. Read-only commands such
    // as `ii history` or `ii outdated` must not trigger it.
    let mutating_command = matches!(cli.command, Some(ref command) if command.mutates_state());
    if mutating_command
        && !matches!(cli.command, Some(Commands::Outdated { .. }))
        && !overrides.dry_run
        && !config.dry_run()
    {
        let recovery = ii::core::transaction::Transaction::recover_pending(&config.journal_dir)?;
        for transaction_id in recovery.recovered {
            out.warning(format!(
                "Recovered interrupted ii-managed file transaction: {}",
                transaction_id
            ));
        }
        for failure in recovery.failures {
            out.warning(format!(
                "Transaction recovery needs manual attention: {failure}"
            ));
        }
    }
    let prompt_behavior = overrides.prompt_behavior();
    let skip_auto_cleanup = !mutating_command
        || overrides.dry_run
        || config.dry_run()
        || matches!(
            cli.command.as_ref(),
            Some(
                Commands::Cleanup { .. }
                    | Commands::InternalWorker { .. }
                    | Commands::Outdated { .. }
            )
        );

    if !skip_auto_cleanup {
        ii::app::common::cleanup::check_auto_cleanup(config, prompt_behavior)?;
    }

    // Single match over the canonical command enum.
    match cli.command {
        None => unreachable!("bare invocation handled above"),
        Some(Commands::Install {
            packages,
            refresh,
            insecure: _,
            checksum: _,
            slot,
            format,
            asset,
            prerelease,
            version,
            arch,
            libc,
            component,
            link_all,
            desktop,
            cli: cli_flag,
            name,
        }) => {
            let mut pm = PackageManagerExecutor::new(config)?
                // NOTE: .with_sudo() is intentionally NOT called here.
                //
                // Strict privilege model: The user must run `sudo ii` directly
                // rather than having ii internally use sudo.
                .with_animation(config.loading_animation());
            if config.dry_run() || overrides.dry_run {
                pm = pm.with_dry_run();
            }

            let git_options = ii::app::git::GitInstallOptions {
                format: format.or_else(|| {
                    config
                        .git_format_preference()
                        .map(std::string::ToString::to_string)
                }),
                asset,
                prerelease,
                version,
                arch,
                libc,
                component,
                link_all,
                create_desktop: if desktop {
                    Some(true)
                } else if cli_flag {
                    Some(false)
                } else {
                    None
                },
            };
            let install_options = ii::app::workflow::InstallOptions {
                slot,
                git: git_options,
                prompt: prompt_behavior,
                name,
            };

            rt.block_on(cmd_install(
                config,
                &mut history,
                packages,
                pm,
                overrides.user,
                overrides.system,
                refresh,
                install_options,
            ))?;
        }
        Some(Commands::Remove {
            packages,
            all_slots,
        }) => {
            rt.block_on(cmd_remove(
                config,
                &mut history,
                packages,
                all_slots,
                prompt_behavior,
            ))?;
        }
        Some(Commands::Run {
            package,
            slot,
            background,
        }) => {
            rt.block_on(cmd_run(&app_state, &package, slot.as_deref(), background))?;
        }
        Some(Commands::Purge {
            packages,
            all_slots,
        }) => {
            rt.block_on(cmd_purge(
                config,
                &mut history,
                packages,
                all_slots,
                prompt_behavior,
            ))?;
        }
        Some(Commands::Update {
            packages,
            refresh,
            insecure: _,
            checksum: _,
            all,
        }) => {
            rt.block_on(cmd_update(
                config,
                &mut history,
                packages,
                refresh,
                all,
                false,
                prompt_behavior,
            ))?;
        }
        Some(Commands::Outdated {
            packages,
            refresh,
            all,
        }) => {
            rt.block_on(cmd_update(
                config,
                &mut history,
                packages,
                refresh,
                all,
                true,
                prompt_behavior,
            ))?;
        }
        Some(Commands::Refresh {
            type_filter,
            additional,
            ..
        }) => {
            rt.block_on(cmd_refresh(
                config,
                prompt_behavior,
                type_filter,
                additional,
            ))?;
        }
        Some(Commands::History {
            action,
            limit,
            package,
            operation,
            source,
            status,
            plain,
            json,
        }) => match action {
            Some(ii::HistoryAction::Show { id }) => {
                cmd_history_show(&history, id, overrides.verbose)?
            }
            None => cmd_history(
                &history,
                limit,
                package.as_deref(),
                operation.as_deref(),
                source.as_deref(),
                status.as_deref(),
                plain,
                json,
            )?,
        },
        Some(Commands::Cleanup {
            all,
            expired,
            full,
            downloads,
            git,
            repo,
        }) => {
            cmd_cleanup(
                config,
                all,
                expired,
                full,
                downloads,
                git,
                repo,
                prompt_behavior,
            )?;
        }
        Some(Commands::Undo { id }) => {
            rt.block_on(cmd_undo(
                config,
                &mut history,
                id,
                overrides.yes,
                overrides.non_interactive,
            ))?;
        }
        Some(Commands::Redo { id }) => {
            rt.block_on(cmd_redo(
                config,
                &mut history,
                id,
                overrides.yes,
                overrides.non_interactive,
            ))?;
        }
        Some(Commands::Trust { .. }) => unreachable!("trust handled before database startup"),
        Some(Commands::Key { action }) => match action {
            ii::cli::KeyAction::List => {
                for key in ii::infra::gpg::list_keys()? {
                    println!("{key}");
                }
            }
            ii::cli::KeyAction::Remove { name } => ii::infra::gpg::remove_key(&name)?,
        },
        Some(Commands::Repo { action }) => {
            rt.block_on(cmd_repo(&app_state, action, overrides.verbose))?;
        }
        Some(Commands::Build { path, install }) => {
            cmd_build(config, &path, install)?;
        }
        Some(Commands::Search {
            package,
            repo,
            all,
            json,
        }) => {
            rt.block_on(cmd_search(&app_state, &package, repo, all, json))?;
        }
        Some(Commands::List {
            type_filter,
            all: _,
            name,
            slots,
            json,
        }) => {
            rt.block_on(cmd_list(
                &app_state,
                &history,
                type_filter.as_deref(),
                name.as_deref(),
                slots,
                json,
            ))?;
        }
        Some(Commands::Info { package, json }) => {
            cmd_info(&history, &package, json)?;
        }
        Some(Commands::Status { json }) => {
            cmd_status(&app_state, &history, json)?;
        }
        Some(Commands::Fix { action }) => match action {
            ii::FixAction::Locks => {
                cmd_fix_locks(overrides.dry_run, prompt_behavior)?;
            }
        },
        Some(Commands::Lang { action }) => {
            rt.block_on(cmd_language(config, &history, action, prompt_behavior))?;
        }
        Some(Commands::Customize { action }) => {
            rt.block_on(cmd_customize(config, action))?;
        }
        Some(Commands::Config { action }) => {
            cmd_config(config, action)?;
        }
        Some(Commands::InternalWorker { task }) => {
            rt.block_on(cmd_worker(task))?;
        }
        Some(Commands::SelfUninstall { yes, purge }) => {
            cmd_self_uninstall(config, yes, purge)?;
        }
        Some(
            Commands::Completions { .. }
            | Commands::Features { .. }
            | Commands::Test { .. }
            | Commands::Db { .. }
            | Commands::SelfInfo { .. }
            | Commands::SelfRegister { .. }
            | Commands::SelfRollback { .. },
        ) => {
            unreachable!("handled before initialization")
        }
    }

    Ok(())
}

fn command_name(command: Option<&Commands>) -> Option<&'static str> {
    match command {
        None => None,
        Some(Commands::Refresh { .. }) => Some("refresh"),
        Some(Commands::Install { .. }) => Some("install"),
        Some(Commands::Remove { .. }) => Some("remove"),
        Some(Commands::Purge { .. }) => Some("purge"),
        Some(Commands::Update { .. }) => Some("update"),
        Some(Commands::Outdated { .. }) => Some("outdated"),
        Some(Commands::Run { .. }) => Some("run"),
        Some(Commands::Info { .. }) => Some("info"),
        Some(Commands::Status { .. }) => Some("status"),
        Some(Commands::Fix { .. }) => Some("fix"),
        Some(Commands::Lang { .. }) => Some("lang"),
        Some(Commands::Customize { .. }) => Some("customize"),
        Some(Commands::Config { .. }) => Some("config"),
        _ => None,
    }
}

/// Helper function to get AppState with a specific config mode
fn get_app_state_with_mode(mode: ConfigMode) -> Result<AppState> {
    use ii::app::initialize_app;
    use ii::config::Config;

    let config = Config::with_mode(mode)?;
    initialize_app(config)
}

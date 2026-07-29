use clap::Parser;
use ii::app::{get_app_state, AppState};
use ii::cli::commands::{
    cmd_app_config, cmd_build, cmd_cleanup, cmd_cross, cmd_history, cmd_history_show, cmd_install,
    cmd_list, cmd_purge, cmd_redo, cmd_refresh, cmd_remove, cmd_repo, cmd_ru, cmd_run, cmd_search,
    cmd_self_uninstall, cmd_tar, cmd_undo, cmd_update, cmd_version, cmd_worker,
};
use ii::cli::completions::{install_tlsh_completion, validate_workspace_shell};
use ii::cli::output::{self, Output, Verbosity};
use ii::cli::theme::{ThemeConfig, ThemeName};
use ii::cli::user_messages::ErrorReporter;
use ii::infra::loading_animations::{LoadingAnimation, LoadingAnimator};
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
fn init_logging(config: &Config, verbose: bool, debug: bool) -> Result<()> {
    // Create log file with timestamp
    let log_file = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&config.log_path)
        .map_err(IiError::IoError)?;

    // Set log level based on verbose flag
    // Default: WARN (quiet mode), with --verbose: INFO
    let log_level = if debug {
        tracing_subscriber::filter::LevelFilter::DEBUG
    } else if verbose {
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

/// Demo mode - shows loading animation demo with greeting
fn cmd_demo(cli: &Cli) {
    use std::io;
    let mut stdout = io::stdout();

    // Run the loading animation demo
    let animation = cli
        .animation
        .as_deref()
        .and_then(|value| value.parse::<LoadingAnimation>().ok())
        .unwrap_or(LoadingAnimation::Random);
    let animator = LoadingAnimator::new(animation);
    animator.show(&mut stdout, &format!("Demo: {} process", cli.process), 3);

    // Print greeting using Output API
    let out = Output::new();
    if let Some(name) = &cli.name {
        out.print(format!("Hello, {}!", name));
    } else {
        out.print("Hello, world!");
    }

    // Print verbose info if enabled
    if cli.verbose {
        out.normal("Verbose mode enabled.");
        out.normal(format!(
            "Animation: {}",
            cli.animation.as_deref().unwrap_or("random")
        ));
        out.normal(format!("Process type: {}", cli.process));
    }
}

/// Main entry point for ii
fn main() {
    let cli = Cli::parse_from(ii::cli::shortcuts::expand_args(std::env::args_os()));
    let command = command_name(cli.command.as_ref());
    if let Err(error) = run(cli) {
        ErrorReporter::show_error_for_command(&error, command);
        std::process::exit(1);
    }
}

/// Run the CLI after argument parsing so every returned top-level error is
/// rendered through ErrorReporter instead of Rust's default termination text.
fn run(cli: Cli) -> Result<()> {
    let verbosity = if cli.quiet {
        Verbosity::Quiet
    } else if cli.verbose {
        Verbosity::Verbose
    } else {
        Verbosity::Normal
    };
    output::init(verbosity);
    if let Some(style) = cli.output_style {
        output::set_style(style);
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
    if matches!(
        cli.command,
        Some(Commands::Config {
            action: ii::cli::ConfigAction::Check
        })
    ) {
        let mode = determine_config_mode(&cli)?;
        let config = Config::with_mode(mode)?;
        let report = ii::config::validation::validate_main_config_root(&config.root_dir);
        let out = Output::new();
        for issue in &report.issues {
            match issue.level {
                ii::config::validation::ConfigIssueLevel::Warning => {
                    out.raw_error(out.format_warning(&format!(
                        "{}: {}",
                        issue.path.display(),
                        issue.message
                    )));
                }
                ii::config::validation::ConfigIssueLevel::Error => {
                    out.error(format!("{}: {}", issue.path.display(), issue.message));
                }
            }
        }
        if report.has_errors() {
            return Err(IiError::ConfigParseError(
                "configuration check failed".to_string(),
            ));
        }
        out.print("Configuration check passed.");
        return Ok(());
    }
    // Create tokio runtime for async operations
    let rt = tokio::runtime::Runtime::new()
        .map_err(|e| IiError::Unknown(format!("Failed to create tokio runtime: {}", e)))?;

    // Handle demo mode
    if cli.demo {
        cmd_demo(&cli);
        return Ok(());
    }

    // Determine configuration mode based on CLI flags and privileges
    let config_mode = determine_config_mode(&cli)?;

    // Initialize AppState with the determined mode
    let mut app_state = match config_mode {
        ConfigMode::System => {
            // Try system config first, fall back to user if not accessible
            match get_app_state_with_mode(ConfigMode::System) {
                Ok(state) => {
                    tracing::info!("Using system-wide configuration");
                    state
                }
                Err(e) => {
                    tracing::warn!(
                        "System configuration not accessible ({}), falling back to user configuration",
                        e
                    );
                    get_app_state()?
                }
            }
        }
        ConfigMode::User => {
            tracing::info!("Using user-local configuration");
            get_app_state()?
        }
    };

    app_state.config.apply_cache_cli_overrides(
        cli.cache_dir.clone(),
        if cli.no_auto_cleanup {
            Some(false)
        } else {
            None
        },
        cli.cache_threshold.as_deref(),
    )?;
    app_state
        .config
        .apply_output_style_cli_override(cli.output_style);

    let config = &app_state.config;

    // Set loading animation from CLI argument
    if let Some(animation_arg) = cli.animation.as_deref() {
        if let Ok(_animation) = animation_arg.parse::<LoadingAnimation>() {
            // Note: config is immutable in AppState, so we can't change it
            // This would need to be handled differently if runtime animation changes are needed
            tracing::info!(
                "Animation requested: {} (immutable in AppState)",
                animation_arg
            );
        } else {
            output::error(format!(
                "Invalid animation type '{}'. Using current configured animation '{}'.",
                animation_arg,
                config.loading_animation()
            ));
        }
    }

    // Set dry run mode from CLI argument
    if cli.dry_run {
        // Note: config is immutable in AppState
        tracing::info!("Dry run requested (immutable in AppState)");
    }

    // Initialize logging with file and console output
    init_logging(config, cli.verbose, cli.debug)?;
    let debug_log_path = ii::infra::debug::init(
        config,
        cli.debug || cli.debug_log.is_some(),
        cli.debug_log.as_deref(),
    );

    // Initialize global output with verbosity
    let selected_theme = if let Some(theme) = cli.theme.as_deref() {
        theme
            .parse::<ThemeName>()
            .map_err(IiError::ConfigParseError)?
    } else {
        config.theme()
    };
    let output_theme = ThemeConfig::load(selected_theme);
    let use_colors = ThemeConfig::should_use_colors();
    let selected_output_style = config.output_style();
    output::configure_with_theme(verbosity, use_colors, selected_output_style, output_theme);

    tracing::info!("ii v{} starting", VERSION);
    tracing::info!("Loading animation: {}", config.loading_animation());
    tracing::info!("Configuration mode: {:?}", config.mode);
    tracing::info!("CLI output theme: {}", selected_theme);
    tracing::info!("CLI output style: {}", selected_output_style);

    // Use Output API for user-facing messages
    let out = Output::with_verbosity(verbosity);
    if cli.verbose {
        out.normal("Verbose mode enabled.");
    }
    if let Some(path) = debug_log_path {
        out.normal(format!("Debug log enabled: {}", path.display()));
        ii::infra::debug::log("main", &format!("debug_log_path={}", path.display()));
    }

    if cli.dry_run {
        out.normal("Dry run mode enabled - commands will not be executed.");
    }

    // Initialize history database from AppState
    let mut history = History::new(&config.db_path)?;
    history.init()?;
    let prompt_behavior = ii::cli::prompts::PromptBehavior::new(cli.yes, cli.no_confirm);
    let skip_auto_cleanup = matches!(
        cli.command.as_ref(),
        Some(Commands::Cleanup { .. } | Commands::InternalWorker { .. })
    );

    if !skip_auto_cleanup {
        ii::app::common::cleanup::check_auto_cleanup(config, prompt_behavior)?;
    }

    // Dispatch commands
    match cli.command {
        None => {
            rt.block_on(cmd_refresh(config, prompt_behavior, None))?;
            rt.block_on(cmd_update(
                config,
                &mut history,
                Vec::new(),
                prompt_behavior,
            ))?;
        }
        Some(Commands::Install {
            packages,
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
            // rather than having ii internally use sudo. This means:
            // - For system operations: run `sudo ii install <pkg>`
            // - For user operations: run `ii install <pkg>`
            //
            // When running as root (via sudo), the PackageManagerExecutor
            // already has root privileges and doesn't need to re-invoke sudo.
            // For unprivileged operations (downloads, extractions), privilege
            // separation is handled by Worker processes that drop to an
            // unprivileged user (see src/worker/mod.rs).
            .with_animation(config.loading_animation());
            if config.dry_run() {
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
                    None // Ask interactively
                },
            };
            let install_options = ii::app::workflow::InstallOptions {
                slot: cli.slot.clone(),
                git: git_options,
                prompt: prompt_behavior,
                name,
            };

            rt.block_on(cmd_install(
                config,
                &mut history,
                packages,
                pm,
                cli.user,
                cli.system,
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
        Some(Commands::Purge { packages }) => {
            rt.block_on(cmd_purge(config, &mut history, packages))?;
        }
        Some(Commands::Update { packages }) => {
            rt.block_on(cmd_update(config, &mut history, packages, prompt_behavior))?;
        }
        Some(Commands::Refresh { type_filter }) => {
            rt.block_on(cmd_refresh(config, prompt_behavior, type_filter))?;
        }
        Some(Commands::Ri { packages }) => {
            let mut pm = PackageManagerExecutor::new(config)?
                // NOTE: .with_sudo() intentionally not called: see Install command comment above
                .with_animation(config.loading_animation());
            if config.dry_run() {
                pm = pm.with_dry_run();
            }
            rt.block_on(cmd_refresh(config, prompt_behavior, None))?;
            rt.block_on(cmd_install(
                config,
                &mut history,
                packages,
                pm,
                cli.user,
                cli.system,
                ii::app::workflow::InstallOptions {
                    slot: cli.slot.clone(),
                    git: ii::app::git::GitInstallOptions::default(),
                    prompt: prompt_behavior,
                    name: None,
                },
            ))?;
        }
        Some(Commands::Ru { type_filter }) => {
            rt.block_on(cmd_ru(config, &mut history, type_filter, prompt_behavior))?;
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
            Some(ii::HistoryAction::Show { id }) => cmd_history_show(&history, id, cli.verbose)?,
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
            downloads,
            git,
            repo,
        }) => {
            cmd_cleanup(config, all, expired, downloads, git, repo, prompt_behavior)?;
        }
        Some(Commands::Undo { id }) => {
            rt.block_on(cmd_undo(config, &mut history, id, cli.yes, cli.no_confirm))?;
        }
        Some(Commands::Redo { id }) => {
            rt.block_on(cmd_redo(config, &mut history, id, cli.yes, cli.no_confirm))?;
        }
        Some(Commands::Repo { action }) => {
            rt.block_on(cmd_repo(&app_state, action, cli.verbose))?;
        }
        Some(Commands::Cross { action }) => {
            rt.block_on(cmd_cross(&app_state, &mut history, action, prompt_behavior))?;
        }
        Some(Commands::Version) => {
            cmd_version();
        }
        Some(Commands::Build { path, install }) => {
            cmd_build(config, &path, install)?;
        }
        Some(Commands::Search { package }) => {
            rt.block_on(cmd_search(&app_state, &package))?;
        }
        Some(Commands::List {
            type_filter,
            name,
            updates,
            slots,
        }) => {
            rt.block_on(cmd_list(
                &app_state,
                &history,
                type_filter.as_deref(),
                name.as_deref(),
                updates,
                slots,
            ))?;
        }
        Some(Commands::Tar { action }) => {
            rt.block_on(cmd_tar(&app_state, action, prompt_behavior))?;
        }
        Some(Commands::InternalWorker { task }) => {
            // Worker commands don't use the standard config loading/logging path usually,
            // but for now reusing them is fine.
            rt.block_on(cmd_worker(task))?;
        }
        Some(Commands::AppConfig { action }) => {
            rt.block_on(cmd_app_config(config, action))?;
        }
        Some(Commands::SelfUninstall { yes, purge }) => {
            cmd_self_uninstall(config, yes, purge)?;
        }
        Some(Commands::Completions { .. } | Commands::Config { .. }) => {
            unreachable!("handled before initialization")
        }
    }

    Ok(())
}

fn command_name(command: Option<&Commands>) -> Option<&'static str> {
    match command {
        None | Some(Commands::Refresh { .. }) => Some("refresh"),
        Some(Commands::Install { .. }) => Some("install"),
        Some(Commands::Remove { .. }) => Some("remove"),
        Some(Commands::Purge { .. }) => Some("purge"),
        Some(Commands::Update { .. }) => Some("update"),
        Some(Commands::Ri { .. }) => Some("ri"),
        Some(Commands::Ru { .. }) => Some("ru"),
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

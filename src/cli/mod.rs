use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

pub mod commands;
pub mod completions;
pub mod features;
pub mod logo;
pub mod output;
pub mod prompts;
pub mod render;
pub mod selectors;
pub mod shell_setup;
pub mod shortcuts;
pub mod theme;
pub mod user_messages;

fn help_styles() -> clap::builder::Styles {
    use clap::builder::styling::AnsiColor;
    clap::builder::Styles::styled()
        .header(AnsiColor::Cyan.on_default().bold())
        .usage(AnsiColor::Cyan.on_default().bold())
        .literal(clap::builder::styling::Style::new().bold())
        .placeholder(AnsiColor::Cyan.on_default())
}

/// CLI argument parser for ii.
#[derive(Parser, Debug)]
#[command(name = "ii", styles = help_styles(), after_help = "Examples:
  ii ripgrep                         Install a native package
  ii git:https://github.com/sharkdp/bat
  ii outdated all:                  Check for available updates
  ii history                         Review recent changes")]
#[command(author, version = crate::VERSION, about, long_about = None)]
pub struct Cli {
    /// Select a database for this invocation. Use 'standard' for the standard path.
    #[arg(long, global = true)]
    pub database: Option<String>,

    /// Suppress normal stdout output. Errors still go to stderr.
    #[arg(short = 'q', long, global = true)]
    pub quiet: bool,

    /// Verbose output
    #[arg(short, long, global = true)]
    pub verbose: bool,

    /// Enable global debug diagnostics logging
    #[arg(long, global = true)]
    pub debug: bool,

    /// Custom debug diagnostics log path (implies --debug)
    #[arg(long, value_name = "PATH", global = true)]
    pub debug_log: Option<String>,

    /// Dry run mode (show commands without executing)
    #[arg(long, global = true)]
    pub dry_run: bool,

    /// Force system-wide mode (requires root/sudo)
    ///
    /// This flag forces system-wide installation for all package types.
    /// When using this flag, run ii with sudo: `sudo ii --system install <pkg>`
    ///
    /// Note: Native packages (apt/pacman/dnf) always require system-wide mode.
    /// Flatpak and AppImage prefer user-local mode by default.
    ///
    /// Privilege model: When running as root, ii uses privilege separation
    /// for unsafe operations (downloads, extractions) via unprivileged workers.
    #[arg(long, global = true, conflicts_with = "user")]
    pub system: bool,

    /// Force user-local mode (no sudo required)
    ///
    /// This flag forces user-local installation for supported package types.
    /// No root privileges are needed: packages are installed to user directories.
    ///
    /// Note: Not valid for native packages (apt/pacman/dnf) which require root.
    /// Supported for: Flatpak, AppImage, Tarball, Build, Cross-distro, Git.
    #[arg(long, global = true, conflicts_with = "system")]
    pub user: bool,

    /// Auto-answer yes to all prompts
    #[arg(short = 'y', long, global = true)]
    pub yes: bool,

    /// Fail when a prompt would be required (for scripts)
    #[arg(long, global = true)]
    pub non_interactive: bool,

    /// Override cache directory for this run
    #[arg(long, value_name = "PATH", global = true)]
    pub cache_dir: Option<PathBuf>,

    /// Disable startup auto-cleanup for this run
    #[arg(long, global = true)]
    pub no_auto_cleanup: bool,

    /// Override startup cleanup threshold (for example: 500MB, 2GB)
    #[arg(long, value_name = "SIZE", global = true)]
    pub cache_threshold: Option<String>,

    /// Override theme (default, dark, light, monochrome)
    #[arg(long, value_name = "THEME", global = true)]
    pub theme: Option<String>,

    /// Override output style for this run (polished or compact)
    #[arg(long, value_name = "STYLE", global = true, value_parser = parse_output_style)]
    pub output_style: Option<output::OutputStyle>,

    /// Disable progress indicators for this run
    #[arg(long, global = true)]
    pub no_progress: bool,

    /// Disable ANSI colors for this run
    #[arg(long, global = true)]
    pub no_color: bool,

    /// Max concurrent downloads (1-16, default: 4)
    #[arg(long, value_name = "N", default_value = "4", global = true)]
    pub concurrent: usize,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

fn parse_output_style(value: &str) -> Result<output::OutputStyle, String> {
    value.parse()
}

/// Typed runtime overrides derived once from parsed CLI fields.
///
/// Handlers receive this value instead of inspecting raw argument strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeOverrides {
    pub system: bool,
    pub user: bool,
    pub dry_run: bool,
    pub yes: bool,
    pub non_interactive: bool,
    pub quiet: bool,
    pub verbose: bool,
    pub debug: bool,
    pub debug_log: Option<String>,
    pub theme: Option<String>,
    pub output_style: Option<output::OutputStyle>,
    pub no_progress: bool,
    pub no_color: bool,
    pub concurrent: usize,
    pub cache_dir: Option<PathBuf>,
    pub no_auto_cleanup: bool,
    pub cache_threshold: Option<String>,
}

impl RuntimeOverrides {
    /// Build runtime overrides from a parsed CLI value.
    pub fn from_cli(cli: &Cli) -> crate::core::errors::Result<Self> {
        if cli.system && cli.user {
            return Err(crate::core::errors::IiError::ConfigParseError(
                "Cannot specify both --system and --user flags".to_string(),
            ));
        }
        let concurrent = cli.concurrent.clamp(1, 16);
        Ok(Self {
            system: cli.system,
            user: cli.user,
            dry_run: cli.dry_run,
            yes: cli.yes,
            non_interactive: cli.non_interactive,
            quiet: cli.quiet,
            verbose: cli.verbose,
            debug: cli.debug,
            debug_log: cli.debug_log.clone(),
            theme: cli.theme.clone(),
            output_style: cli.output_style,
            no_progress: cli.no_progress,
            no_color: cli.no_color,
            concurrent,
            cache_dir: cli.cache_dir.clone(),
            no_auto_cleanup: cli.no_auto_cleanup,
            cache_threshold: cli.cache_threshold.clone(),
        })
    }

    /// Convert overrides into prompt behavior for interactive workflows.
    pub fn prompt_behavior(&self) -> prompts::PromptBehavior {
        prompts::PromptBehavior::from_cli(self.yes, self.non_interactive)
    }

    /// Resolve output verbosity from quiet/verbose flags.
    pub fn verbosity(&self) -> output::Verbosity {
        if self.quiet {
            output::Verbosity::Quiet
        } else if self.verbose {
            output::Verbosity::Verbose
        } else {
            output::Verbosity::Normal
        }
    }
}

/// Repository signing key management.
#[derive(Subcommand, Debug)]
pub enum KeyAction {
    /// List stored repository keys
    List,
    /// Remove the key stored for a repository
    Remove { name: String },
}

/// Main commands for ii.
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Show supported installation scopes and compiled features
    Features {
        /// Print machine-readable information
        #[arg(long)]
        json: bool,
    },

    /// Inspect and maintain SQLite databases
    Db {
        #[command(subcommand)]
        action: DbAction,
    },

    /// Print a bundled shell completion script
    ///
    /// Use --workspace with tlsh to install the completion in a workspace.
    Completions {
        #[arg(value_enum)]
        shell: CompletionShell,

        /// Install the tlsh completion in this workspace
        #[arg(long, value_name = "WORKSPACE")]
        workspace: Option<PathBuf>,

        /// Replace a different existing tlsh completion in the workspace
        #[arg(long, requires = "workspace")]
        force: bool,
    },

    /// Inspect and mutate persistent ii configuration
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },

    /// Install one or more packages
    ///
    /// Downloads require a trusted checksum when one cannot be obtained from
    /// the source. Supply it with --checksum. Use --insecure only for trusted third-party files.
    #[command(alias = "add", alias = "i")]
    Install {
        packages: Vec<String>,

        /// Skip third-party artifact checksums and publisher signatures for this command (unsafe)
        #[arg(long, visible_alias = "skip-verification", conflicts_with = "checksum")]
        insecure: bool,

        /// Expected SHA256 digest for the downloaded artifact
        #[arg(long, value_name = "SHA256", value_parser = crate::infra::verification::parse_checksum)]
        checksum: Option<String>,

        /// Refresh relevant metadata before installing
        #[arg(long)]
        refresh: bool,

        /// Install to a specific slot (for multiple versions)
        #[arg(long, value_name = "SLOT")]
        slot: Option<String>,

        /// Preferred release asset format for git installs
        ///
        /// Supported: tar.gz, tar.xz, tar.bz2, tar.zst, zip, rpm, deb, appimage
        #[arg(long)]
        format: Option<String>,

        /// Release asset selection for git installs (1-based index or exact file name)
        #[arg(long, value_name = "NUMBER|NAME")]
        asset: Option<String>,

        /// Include pre-release versions when selecting the latest git release
        #[arg(long)]
        prerelease: bool,

        /// Install a specific git release tag/version (for git: URLs)
        #[arg(long)]
        version: Option<String>,

        /// Override architecture detection for git asset matching
        #[arg(long)]
        arch: Option<String>,

        /// Override libc detection for git asset matching (gnu or musl)
        #[arg(long)]
        libc: Option<String>,

        /// Install specific component from multi-binary packages (e.g., garden, soilvm)
        #[arg(long, value_name = "NAME")]
        component: Option<String>,

        /// Link all binaries from the package (useful for language toolchains with dev tools)
        #[arg(long, conflicts_with = "component")]
        link_all: bool,

        /// Create a .desktop file for the application (show in app launcher)
        #[arg(long, conflicts_with = "cli")]
        desktop: bool,

        /// Skip .desktop file creation (CLI-only install, no app launcher entry)
        #[arg(long, conflicts_with = "desktop")]
        cli: bool,

        /// Override package name for url: installs (used for binary name, cache, and launcher)
        #[arg(long, value_name = "NAME")]
        name: Option<String>,
    },

    /// Remove one or more packages
    #[command(alias = "rm")]
    Remove {
        packages: Vec<String>,

        /// Remove all slots for the package(s)
        #[arg(long)]
        all_slots: bool,
    },

    /// Purge one or more packages (remove including configuration files)
    Purge {
        packages: Vec<String>,

        /// Purge all slots for the package(s)
        #[arg(long)]
        all_slots: bool,
    },

    /// Run an installed package
    ///
    /// Usage: ii run <package> or ii run <package>@<slot>
    Run {
        /// Package name, optionally with slot (e.g., firefox@nightly)
        package: String,

        /// Slot to run (alternative to @syntax)
        #[arg(long)]
        slot: Option<String>,

        /// Run in background without waiting for the process to exit
        #[arg(short = 'b', long)]
        background: bool,
    },

    /// Update installed packages
    ///
    /// Default: ii-managed packages and ii itself. Use sys: for native packages and all: for every eligible source,
    /// including a self-managed ii installation. Type selectors are
    /// sys:, git:, deb:, rpm:, zst:, tar:, app:, fpk:, and lang:.
    #[command(alias = "up")]
    Update {
        /// Optional package names or type selectors (for example: ii update ii)
        packages: Vec<String>,

        /// Skip third-party artifact checksums and publisher signatures for this command (unsafe)
        #[arg(long, visible_alias = "skip-verification", conflicts_with = "checksum")]
        insecure: bool,

        /// Expected SHA256 digest for a single updated artifact
        #[arg(long, value_name = "SHA256", value_parser = crate::infra::verification::parse_checksum)]
        checksum: Option<String>,

        /// Refresh relevant metadata before updating
        #[arg(long)]
        refresh: bool,

        /// Update every eligible source (equivalent to all:)
        #[arg(long)]
        all: bool,
    },

    /// Show available updates without applying them
    Outdated {
        /// Package names or source selectors, such as lang: or sys:
        packages: Vec<String>,
        /// Check every source (equivalent to all:)
        #[arg(long)]
        all: bool,
        /// Refresh repository metadata before checking
        #[arg(long)]
        refresh: bool,
    },

    /// Refresh package manager cache
    #[command(alias = "sync")]
    Refresh {
        /// Optional type filter to refresh only specific repository types
        ///
        /// Supported types: all, sys, deb, rpm, zst, tar
        type_filter: Option<String>,

        /// Additional repository source selectors
        additional: Vec<String>,

        /// Refresh both managed and native metadata
        #[arg(long)]
        all: bool,
    },

    /// Show operation history
    #[command(alias = "log")]
    History {
        #[command(subcommand)]
        action: Option<HistoryAction>,

        /// Maximum number of history entries to show
        #[arg(short, long)]
        limit: Option<usize>,

        /// Filter history by package name
        #[arg(long)]
        package: Option<String>,

        /// Filter history by operation type (install, remove, update, purge, ...)
        #[arg(long)]
        operation: Option<String>,

        /// Filter history by source type (native, git-github, appimage, ...)
        #[arg(long)]
        source: Option<String>,

        /// Filter by operation state: ok, failed, or undone
        #[arg(long)]
        status: Option<String>,

        /// Print stable, uncolored wide columns without footer hints
        #[arg(long, conflicts_with = "json")]
        plain: bool,

        /// Print a stable JSON array to stdout
        #[arg(long, conflicts_with = "plain")]
        json: bool,
    },

    /// Clean cache entries
    #[command(alias = "clean")]
    Cleanup {
        /// Clean all cache entries
        #[arg(long, conflicts_with_all = ["expired", "full", "downloads", "git", "repo"])]
        all: bool,

        /// Clean only expired entries (the default)
        #[arg(long, conflicts_with = "full")]
        expired: bool,

        /// Clean all entries in selected cache categories
        #[arg(long)]
        full: bool,

        /// Clean expired download cache entries
        #[arg(long)]
        downloads: bool,

        /// Clean expired git metadata cache entries
        #[arg(long)]
        git: bool,

        /// Clean expired repository metadata cache entries
        #[arg(long)]
        repo: bool,
    },

    /// Undo the last operation, or a specific operation by ID
    Undo { id: Option<i64> },

    /// Redo the last undone operation, or a specific operation by ID
    Redo { id: Option<i64> },

    /// Manage publisher trust for third-party downloads
    Trust {
        #[command(subcommand)]
        action: crate::infra::trust::Action,
    },
    /// Manage trusted repository signing keys
    Key {
        #[command(subcommand)]
        action: KeyAction,
    },

    /// Repository management
    Repo {
        #[command(subcommand)]
        action: RepoAction,
    },

    /// Build a package from source
    Build {
        /// PKGBUILD source path
        path: PathBuf,

        /// Install after building
        #[arg(short, long)]
        install: bool,
    },

    /// Search configured repositories for a package
    ///
    /// Use sys:QUERY for native packages or all:QUERY / --all for both.
    #[command(alias = "s")]
    Search {
        /// Package name to search for
        package: String,

        /// Search managed and native sources (equivalent to all:QUERY)
        #[arg(long, conflicts_with = "repo")]
        all: bool,

        /// Search configured repositories
        #[arg(long)]
        repo: bool,

        /// Print stable JSON to stdout
        #[arg(long)]
        json: bool,
    },

    /// List packages recorded by ii
    ///
    /// Use `ii list sys:` for native packages or `ii list all:` for both.
    #[command(alias = "ls")]
    List {
        /// Optional source type filter
        ///
        /// Supported: all:, sys:, git:, deb:, rpm:, tar:, zst:, app:, fpk:, lang:
        /// sys: queries all installed native system packages.
        type_filter: Option<String>,

        /// Include the native inventory (equivalent to all:)
        #[arg(long)]
        all: bool,

        /// Filter by package name (case-insensitive substring match)
        #[arg(long)]
        name: Option<String>,

        /// Show slots for packages (display multiple versions)
        #[arg(long)]
        slots: bool,

        /// Print stable JSON to stdout
        #[arg(long)]
        json: bool,
    },

    /// Show detail for one installed package
    Info {
        /// Package name
        package: String,

        /// Print stable JSON to stdout
        #[arg(long)]
        json: bool,
    },

    /// Show system overview and health
    Status {
        /// Print stable JSON to stdout
        #[arg(long)]
        json: bool,
    },

    /// Recover from common local package-manager problems
    Fix {
        #[command(subcommand)]
        action: FixAction,
    },

    /// Manage language runtimes and their toolchains
    Lang {
        #[command(subcommand)]
        action: LanguageAction,
    },

    /// Application customization for installed packages
    Customize {
        #[command(subcommand)]
        action: CustomizeAction,
    },

    /// Test loading animations
    Test {
        /// Loading animation type (dots, moon, bar, rainbow, bouncing, typing, pacman, snake, moving_dots, random)
        #[arg(short, long, value_name = "ANIMATION")]
        animation: Option<String>,

        /// Choose process type for animation testing: fetch, install, compute
        #[arg(short = 'p', long, default_value = "fetch")]
        process: String,

        /// Set a custom name for the test greeting
        #[arg(short = 'n', long)]
        name: Option<String>,
    },

    /// Internal worker process (Hidden)
    ///
    /// This command is used internally by ii to run unprivileged tasks
    /// (downloads, extractions) when the main process is running as root.
    /// Workers verify they are NOT running as root before executing.
    ///
    /// Do not use directly.
    #[command(hide = true)]
    InternalWorker {
        #[command(subcommand)]
        task: WorkerTask,
    },

    /// Inspect the running ii installation
    #[command(name = "self-info")]
    SelfInfo {
        /// Print machine-readable information
        #[arg(long)]
        json: bool,
    },

    /// Restore the previous verified standalone binary
    ///
    /// Checks the selected database against the previous receipt's schema.
    /// Use --dry-run to check compatibility without replacing the binary.
    #[command(name = "self-rollback")]
    SelfRollback {
        /// Skip the confirmation prompt
        #[arg(short = 'y', long)]
        yes: bool,
    },

    /// Record a standalone installation (used by the installer)
    #[command(name = "self-register", hide = true)]
    SelfRegister {
        #[arg(long)]
        release: String,
        #[arg(long)]
        with_assets: bool,
    },

    /// Uninstall ii itself from the system
    ///
    /// Removes the ii binary, man page, and shell completions.
    /// Detects distro-package-manager ownership and refuses to proceed
    /// if ii was installed via apt/dnf/pacman (use your package manager instead).
    #[command(name = "self-uninstall")]
    SelfUninstall {
        /// Skip confirmation prompt
        #[arg(short = 'y', long)]
        yes: bool,

        /// Also remove configuration, data, cache, and log directories
        #[arg(long)]
        purge: bool,
    },
}

/// History subcommands.
#[derive(Subcommand, Debug)]
pub enum HistoryAction {
    /// Show full details for one recorded transaction
    Show { id: i64 },
}

impl Commands {
    /// Whether the command can mutate installed packages, history, or
    /// persistent state.
    ///
    /// Read-only commands skip transaction recovery so a pure inspection
    /// command (for example `ii history`) cannot trigger a side-effecting
    /// rollback of an interrupted file transaction.
    pub fn mutates_state(&self) -> bool {
        match self {
            Commands::Db { .. } | Commands::Trust { .. } => false,
            Commands::Completions { .. } | Commands::Run { .. } | Commands::Test { .. } => false,
            Commands::Config { action } => {
                matches!(action, ConfigAction::Set { .. } | ConfigAction::Edit)
            }
            Commands::Install { .. }
            | Commands::Remove { .. }
            | Commands::Purge { .. }
            | Commands::Refresh { .. }
            | Commands::Cleanup { .. }
            | Commands::Undo { .. }
            | Commands::Redo { .. }
            | Commands::Build { .. }
            | Commands::Fix { .. }
            | Commands::InternalWorker { .. }
            | Commands::SelfUninstall { .. }
            | Commands::SelfRollback { .. }
            | Commands::SelfRegister { .. } => true,
            Commands::Update { .. } => true,
            Commands::History { .. }
            | Commands::Features { .. }
            | Commands::Search { .. }
            | Commands::List { .. }
            | Commands::Info { .. }
            | Commands::SelfInfo { .. }
            | Commands::Status { .. } => false,
            Commands::Outdated { refresh, .. } => *refresh,
            Commands::Key { action } => matches!(action, KeyAction::Remove { .. }),
            Commands::Repo { action } => matches!(
                action,
                RepoAction::Add { .. }
                    | RepoAction::Remove { .. }
                    | RepoAction::Sync
                    | RepoAction::Prune
            ),
            Commands::Lang { action } => action.mutates_state(),
            Commands::Customize { action } => matches!(
                action,
                CustomizeAction::Set { .. }
                    | CustomizeAction::Edit { .. }
                    | CustomizeAction::Delete { .. }
            ),
        }
    }
}

/// Recovery subcommands (`ii fix ...`).
#[derive(Subcommand, Debug)]
pub enum FixAction {
    /// Inspect and clear stale package-manager database locks
    ///
    /// After an interrupted pacman/apt/dpkg run (for example Ctrl+C), a lock
    /// file can remain even though no process holds it. This command only
    /// removes allowlisted lock paths when no process has them open.
    ///
    /// Removal requires root. Use global `--dry-run` to inspect only, and
    /// `-y` to skip the confirmation prompt.
    Locks,
}

#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum CompletionShell {
    Bash,
    Zsh,
    Fish,
    #[value(alias = "tlps")]
    Tlsh,
}

/// Persistent configuration subcommands.
#[derive(Subcommand, Debug)]
pub enum ConfigAction {
    /// Read one configuration key
    Get {
        /// Allowlisted configuration key
        key: String,
    },
    /// Set one configuration key
    Set {
        /// Allowlisted configuration key
        key: String,
        /// New value
        value: String,
    },
    /// Open the configuration file in $EDITOR
    Edit,
    /// Validate configuration without writing
    Check,
    /// Show effective configuration with source labels
    Show,
}

impl CompletionShell {
    pub const fn asset(self) -> &'static str {
        match self {
            Self::Bash => include_str!("../../completions/ii.bash"),
            Self::Zsh => include_str!("../../completions/_ii"),
            Self::Fish => include_str!("../../completions/ii.fish"),
            Self::Tlsh => include_str!("../../completions/ii.tlps"),
        }
    }
}

/// Worker tasks
#[derive(Subcommand, Debug)]
pub enum WorkerTask {
    /// Download a file
    Download {
        /// URL to download
        url: String,
        /// Target path (must be writable by user)
        target: PathBuf,
        /// Expected SHA256 checksum (optional)
        #[arg(long)]
        sha256: Option<String>,
    },
    /// Extract an archive
    Extract {
        /// Source archive path
        source: PathBuf,
        /// Target directory
        target: PathBuf,
    },
    /// Register the installed ii binary in the database
    RegisterSelf {
        /// Installed version
        #[arg(long)]
        version: String,
        /// Installed binary path
        #[arg(long)]
        binary_path: PathBuf,
        /// Repository URL
        #[arg(long, default_value = "https://github.com/davidson-nathan/ii")]
        repository_url: String,
    },
}

/// Repository subcommands
#[derive(Subcommand, Debug)]
pub enum RepoAction {
    /// Add a repository
    ///
    /// For DEB repos, you can specify dist and component either as positional arguments
    /// after the URL, or using --dist and --component flags:
    /// ii repo add deb my-repo https://example.com/repo jammy main
    /// ii repo add deb my-repo https://example.com/repo --dist jammy --component main
    Add {
        #[arg(value_enum)]
        repo_type: RepoTypeArg,

        /// Repository name
        name: String,

        /// Repository URL
        ///
        /// Note: If your URL contains special shell characters like &, ?, or spaces,
        /// wrap the URL in quotes. Example: 'https://example.com?param=value&other=value'
        url: String,

        /// Optional positional arguments for DEB repos: [dist] [component]
        /// These can also be specified using --dist and --component flags
        #[arg(value_name = "DIST_COMPONENT", num_args = 0..=2)]
        extra_args: Vec<String>,

        /// Distribution (for DEB repos)
        #[arg(short, long, value_name = "DIST")]
        dist: Option<String>,

        /// Component (for DEB repos)
        #[arg(short, long, value_name = "COMPONENT")]
        component: Option<String>,

        /// GPG key URL (for DEB/RPM repos)
        ///
        /// If specified, the GPG key will be downloaded and stored in ~/.config/ii/keyrings/
        /// The key can then be used for repository signature verification.
        #[arg(long, value_name = "URL")]
        key_url: Option<String>,

        /// Skip GPG key verification (DANGEROUS)
        ///
        /// Use this flag to explicitly add a repository without GPG key verification.
        /// This is a SECURITY RISK - packages from this repository will not be verified.
        /// Only use this for trusted repositories or testing purposes.
        #[arg(long)]
        no_key: bool,

        /// Archive type (for tarball repos)
        #[arg(short, long)]
        archive_type: Option<String>,

        /// Install path (for tarball repos)
        #[arg(short, long)]
        install_path: Option<String>,
    },

    /// List repositories
    List {
        /// Print stable JSON to stdout
        #[arg(long)]
        json: bool,
    },

    /// Remove a repository
    Remove { name: String },

    /// Search for a package in repositories
    Search { package: String },

    /// Synchronize repositories between config and database
    ///
    /// This command syncs the repository configuration files with the database state.
    /// It will add new repos, update changed repos, and remove orphaned repos.
    Sync,

    /// Show drift status between config and database
    ///
    /// This command displays any differences between the repository configuration
    /// files and the database state without making any changes.
    Status {
        /// Print stable JSON to stdout
        #[arg(long)]
        json: bool,
    },

    /// Prune orphaned repository metadata
    Prune,
}

/// Language lifecycle commands. Tool arguments are passed verbatim.
#[derive(Subcommand, Debug)]
pub enum LanguageAction {
    /// Install a runtime or an explicitly selected component
    Install {
        language: String,
        #[arg(long)]
        version: Option<String>,
        #[arg(long)]
        channel: Option<String>,
        #[arg(long)]
        toolchain: Option<String>,
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        package_manager: Option<String>,
        #[arg(long)]
        slot: Option<String>,
        #[arg(long)]
        garden: bool,
    },
    /// Remove an installed runtime
    Remove { language: String },
    /// Update an installed runtime
    Update {
        language: String,
        /// Select the installed slot to update
        #[arg(long)]
        slot: Option<String>,
    },
    /// List installed languages
    List {
        #[arg(long)]
        json: bool,
    },
    /// Show catalog information for a language
    Info {
        language: String,
        #[arg(long)]
        json: bool,
    },
    /// Select the default installed version
    Default { language: String, version: String },
    /// Forward arguments to the selected language tool
    Tool {
        language: String,
        #[arg(last = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Configure user shell integration, inspect it, or remove the ii block
    ShellSetup {
        /// Defaults to the login shell
        #[arg(value_enum)]
        shell: Option<CompletionShell>,
        /// Report whether initialization is present without editing
        #[arg(long, conflicts_with = "remove")]
        check: bool,
        /// Remove only the unmodified block created by ii
        #[arg(long)]
        remove: bool,
    },
    /// Print opt-in shell initialization code
    ShellInit {
        #[arg(value_enum)]
        shell: CompletionShell,
    },
}

impl LanguageAction {
    pub fn mutates_state(&self) -> bool {
        matches!(
            self,
            Self::Install { .. }
                | Self::Remove { .. }
                | Self::Update { .. }
                | Self::Default { .. }
                | Self::Tool { .. }
                | Self::ShellSetup { check: false, .. }
        )
    }
}

/// Application customization subcommands
#[derive(Subcommand, Debug)]
pub enum CustomizeAction {
    /// List all packages with customizations
    List,

    /// Show configuration for a specific package
    Show {
        /// Package name
        package: String,
    },

    /// Set configuration for a package
    Set {
        /// Package name
        package: String,

        /// Custom display name
        #[arg(long)]
        custom_name: Option<String>,

        /// Custom desktop file path
        #[arg(long)]
        custom_desktop: Option<String>,

        /// Post-installation hook script path
        #[arg(long)]
        post_hook: Option<String>,
    },

    /// Edit configuration for a package
    Edit {
        /// Package name
        package: String,
    },

    /// Delete configuration for a package
    Delete {
        /// Package name
        package: String,
    },
}

/// Repository type argument
#[derive(ValueEnum, Clone, Debug, PartialEq)]
pub enum RepoTypeArg {
    /// Debian/Ubuntu repository
    Deb,

    /// RPM repository
    Rpm,

    /// Tarball source
    Tarball,
}

impl std::fmt::Display for RepoTypeArg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RepoTypeArg::Deb => write!(f, "deb"),
            RepoTypeArg::Rpm => write!(f, "rpm"),
            RepoTypeArg::Tarball => write!(f, "tarball"),
        }
    }
}

/// Print top-level clap help to stdout.
pub fn print_root_help() -> crate::core::errors::Result<()> {
    let mut cmd = Cli::command();
    if !output::Output::new().uses_ansi() {
        cmd = cmd.color(clap::ColorChoice::Never);
    }
    cmd.print_help()
        .map_err(crate::core::errors::IiError::IoError)?;
    println!();
    Ok(())
}

#[cfg(test)]
mod tests;

#[derive(Subcommand, Debug)]
pub enum DbAction {
    /// Show the selected database and its schema version
    Status {
        /// Print status as JSON
        #[arg(long)]
        json: bool,
    },
    /// List the standard and registered databases and the active selection
    ///
    /// The active selection applies to this invocation. The default is saved
    /// for future commands. Missing database files are marked in the list.
    List {
        /// Print database names, paths and selection information as JSON
        #[arg(long)]
        json: bool,
    },
    /// Set the default database, or use 'standard' to reset it
    Use {
        /// Registered database name or standard
        name: String,
    },
    /// Register an existing database
    Add { name: String, path: PathBuf },
    /// Create and register a new database
    Create { name: String, path: PathBuf },
    /// Upgrade databases explicitly
    ///
    /// ii upgrades supported databases when it opens them. Use this
    /// command to upgrade in advance or resume upgrades after a downgrade.
    #[command(after_help = "Preview all databases with: ii db upgrade --all --dry-run")]
    Upgrade {
        /// Show schema changes without upgrading
        #[arg(long)]
        dry_run: bool,
        /// Upgrade the standard and registered databases in this scope
        #[arg(long)]
        all: bool,
    },
    /// Downgrade the selected database after interactive confirmation
    ///
    /// Downgrading can permanently discard records. A backup is created
    /// before conversion. Preview the changes with --dry-run.
    Downgrade {
        /// Target schema version
        #[arg(long)]
        to: u32,
        /// Show the downgrade without changing the database
        #[arg(long)]
        dry_run: bool,
    },
    /// Save a consistent copy of the selected database
    Backup {
        /// New backup file
        #[arg(value_name = "DESTINATION")]
        path: PathBuf,
    },
    /// Restore a backup to a new file
    ///
    /// Without --to, ii creates a uniquely named file beside the backup,
    /// such as snapshot.restored.db. Existing files are never replaced.
    /// The restored database is not automatically registered or selected.
    #[command(after_help = "Example: ii db restore snapshot.db --dry-run")]
    Restore {
        /// Backup file to restore
        #[arg(value_name = "BACKUP")]
        path: PathBuf,
        /// New destination file (defaults to a unique sibling of the backup)
        #[arg(long)]
        to: Option<PathBuf>,
    },
}

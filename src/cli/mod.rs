use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

pub mod commands;
pub mod completions;
pub mod output;
pub mod prompts;
pub mod render;
pub mod shortcuts;
pub mod theme;
pub mod user_messages;

/// CLI argument parser for ii
#[derive(Parser, Debug)]
#[command(name = "ii")]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    /// Loading animation type (dots, moon, bar, rainbow, bouncing, typing, pacman, snake, moving_dots, random)
    #[arg(short, long, value_name = "ANIMATION")]
    pub animation: Option<String>,

    /// Run loading animation demo
    #[arg(long)]
    pub demo: bool,

    /// Choose process type for demo: fetch, install, compute
    #[arg(short = 'p', long, default_value = "fetch")]
    pub process: String,

    /// Set a custom name for demo greeting
    #[arg(short = 'n', long)]
    pub name: Option<String>,

    /// Verbose output
    #[arg(short, long)]
    pub verbose: bool,

    /// Suppress normal stdout output. Errors still go to stderr.
    #[arg(short = 'q', long, global = true)]
    pub quiet: bool,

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
    #[arg(long, global = true)]
    pub system: bool,

    /// Force user-local mode (no sudo required)
    ///
    /// This flag forces user-local installation for supported package types.
    /// No root privileges are needed: packages are installed to user directories.
    ///
    /// Note: Not valid for native packages (apt/pacman/dnf) which require root.
    /// Supported for: Flatpak, AppImage, Tarball, Build, Cross-distro, Git.
    #[arg(long, global = true)]
    pub user: bool,

    /// Auto-answer yes to all prompts
    #[arg(short = 'y', long, global = true)]
    pub yes: bool,

    /// Skip all prompts (for scripts)
    #[arg(long, global = true)]
    pub no_confirm: bool,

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

    /// Max concurrent downloads (1-16, default: 4)
    #[arg(long, value_name = "N", default_value = "4", global = true)]
    pub concurrent: usize,

    /// Disable parallel downloads (same as --concurrent 1)
    #[arg(long, global = true)]
    pub no_parallel: bool,

    /// Install to a specific slot (for multiple versions)
    ///
    /// Use this flag to install a specific version of a package in a named slot.
    /// Example: ii firefox --slot nightly
    #[arg(long, value_name = "SLOT", global = true)]
    pub slot: Option<String>,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

fn parse_output_style(value: &str) -> Result<output::OutputStyle, String> {
    value.parse()
}

/// Main commands for ii
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Print a bundled shell completion script
    Completions {
        #[arg(value_enum)]
        shell: CompletionShell,

        /// Install the tlsh completion in a tlsh workspace
        #[arg(long, value_name = "WORKSPACE")]
        workspace: Option<PathBuf>,

        /// Replace a different existing tlsh completion
        #[arg(long, requires = "workspace")]
        force: bool,
    },

    /// Inspect ii configuration without creating files or directories
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Install one or more packages
    #[command(alias = "add", alias = "i")]
    Install {
        packages: Vec<String>,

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
    Purge { packages: Vec<String> },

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
    #[command(alias = "up")]
    Update {
        /// Optional package names (for example: ii update ii)
        packages: Vec<String>,
    },

    /// Refresh package manager cache
    #[command(alias = "sync")]
    Refresh {
        /// Optional type filter to refresh only specific repository types
        ///
        /// Supported types: sys, git, deb, rpm, zst, tar, app, fpk
        ///
        /// Examples:
        ///   ii refresh sys:    : Refresh only native package manager cache
        ///   ii refresh deb:    : Refresh only DEB repositories
        ///   ii refresh tar:    : Refresh only tarball repositories
        type_filter: Option<String>,
    },

    /// Refresh and install
    Ri { packages: Vec<String> },

    /// Refresh and update
    ///
    /// Refreshes repositories then updates packages. With a type filter,
    /// refreshes only that type's repos and updates only that type.
    ///
    /// Examples:
    ///   ii ru         : Refresh all repos, then update all packages
    ///   ii ru sys:    : Refresh native cache, then update sys packages
    ///   ii ru deb:    : Refresh DEB repos, then update DEB packages
    ///   ii ru tar:    : Refresh tar repos, then update tar packages
    ///   ii ru git:    : Update git packages (no repo refresh needed)
    Ru {
        /// Optional type filter (e.g., sys:, git:, deb:, rpm:, zst:, tar:, app:, fpk:)
        type_filter: Option<String>,
    },

    /// Show operation history
    #[command(alias = "log")]
    History {
        #[command(subcommand)]
        action: Option<HistoryAction>,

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
        #[arg(long)]
        all: bool,

        /// Clean only expired entries
        #[arg(long)]
        expired: bool,

        /// Clean download cache only
        #[arg(long)]
        downloads: bool,

        /// Clean git metadata cache only
        #[arg(long)]
        git: bool,

        /// Clean repository metadata cache only
        #[arg(long)]
        repo: bool,
    },

    /// Undo the last operation, or a specific operation by ID
    Undo { id: Option<i64> },

    /// Redo the last undone operation, or a specific operation by ID
    Redo { id: Option<i64> },

    /// Repository management
    Repo {
        #[command(subcommand)]
        action: RepoAction,
    },

    /// Deprecated: use type: shortcuts such as deb:, rpm:, tar:, zst:, and git:
    Cross {
        #[command(subcommand)]
        action: CrossAction,
    },

    /// Show version information
    Version,

    /// Build a package from source
    Build {
        /// PKGBUILD source path
        path: PathBuf,

        /// Install after building
        #[arg(short, long)]
        install: bool,
    },

    /// Search for a package
    #[command(alias = "s")]
    Search {
        /// Package name to search for
        package: String,
    },

    /// List installed packages
    #[command(alias = "ls")]
    List {
        /// Optional source type filter
        ///
        /// Supported: sys:, git:, deb:, rpm:, tar:, zst:, app:, fpk:
        ///
        /// Examples:
        ///   ii list          : List all packages
        ///   ii list sys:     : List only native/system packages
        ///   ii list git:     : List only git-installed packages
        ///   ii list deb:     : List only DEB packages
        ///   ii list rpm:     : List only RPM packages
        ///   ii list tar:     : List only tarball packages
        ///   ii list app:     : List only AppImage packages
        ///   ii list fpk:     : List only Flatpak packages
        type_filter: Option<String>,

        /// Filter by package name (case-insensitive substring match)
        #[arg(long)]
        name: Option<String>,

        /// Show packages with updates available
        #[arg(long)]
        updates: bool,

        /// Show slots for packages (display multiple versions)
        #[arg(long)]
        slots: bool,
    },

    /// Tarball tool management (slot-aware installs)
    Tar {
        #[command(subcommand)]
        action: TarAction,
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

    /// App configuration management for cross-distro packages
    ///
    /// Manage customizations for installed cross-distro packages including
    /// custom names, desktop files, and hooks.
    AppConfig {
        #[command(subcommand)]
        action: AppConfigAction,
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

#[derive(Clone, Copy, Debug, ValueEnum, PartialEq, Eq)]
pub enum CompletionShell {
    Bash,
    Zsh,
    Fish,
    Tlsh,
}

#[derive(Subcommand, Debug)]
pub enum ConfigAction {
    Check,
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
        #[arg(long, default_value = "https://github.com/nathansandev/ii")]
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
    List,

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
    Status,
}

/// Deprecated cross-distro subcommands retained for compatibility.
#[derive(Subcommand, Debug)]
pub enum CrossAction {
    /// List all installed cross-distro packages and their update status
    List {
        /// Show slots for packages
        #[arg(long)]
        slots: bool,

        /// Filter by package name
        #[arg(long)]
        package: Option<String>,
    },

    /// Deprecated: use `ii refresh`
    Refresh,

    /// Deprecated: use `ii update <type:>` or `ii <type:>`
    Update {
        /// Package name to update
        package: Option<String>,

        /// Reinstall even if already at the latest version
        #[arg(long)]
        overwrite: bool,

        /// Re-select the release asset instead of using the saved selection
        #[arg(long)]
        reselect: bool,
    },

    /// Search for a package in configured repositories
    Search {
        /// Package name to search for
        package: String,
    },

    /// Deprecated: install with type: shortcuts instead
    ///
    /// Packages can be specified with a prefix to explicitly select the repository type:
    /// - rpm:package-name - Search only RPM repositories
    /// - deb:package-name - Search only DEB repositories
    /// - tar:package-name - Search only tarball repositories
    /// - package-name - Search all repository types (default)
    ///
    /// Examples:
    /// ii rpm:nginx - Search only RPM repos for nginx
    /// ii deb:curl - Search only DEB repos for curl
    Install {
        /// Package(s) to install (with optional rpm:/deb:/tar: prefix)
        packages: Vec<String>,

        /// Build and install using makepkg instead of direct extraction (for tarball packages)
        #[arg(long)]
        makepkg: bool,
    },

    /// Remove one or more installed cross-distro packages
    ///
    /// You can pass either the installed package name or the repository name.
    Remove {
        /// Cross package(s) to remove
        packages: Vec<String>,
    },
}

/// Tar install subcommands
#[derive(Subcommand, Debug)]
pub enum TarAction {
    /// Install a tar-managed tool
    Install {
        /// Tool name (go, nodejs, rust, python)
        package: String,

        /// Tool version
        #[arg(long)]
        version: String,

        /// Slot name (defaults to major.minor)
        #[arg(long)]
        slot: Option<String>,

        /// Override download URL
        #[arg(long)]
        url: Option<String>,

        /// Explicit SHA256 checksum
        #[arg(long)]
        checksum: Option<String>,

        /// URL to checksum file/content
        #[arg(long)]
        checksum_url: Option<String>,

        /// Do not set this slot as default
        #[arg(long)]
        no_default: bool,
    },

    /// List installed tar-managed tools
    List {
        /// Optional package filter
        package: Option<String>,
    },

    /// Run a tar-managed tool from default slot or package@slot
    Run {
        /// Package name or package@slot
        package: String,

        /// Arguments passed to the tool
        args: Vec<String>,
    },

    /// Set default slot for a package
    Default {
        /// Package name
        package: String,
        /// Slot name
        slot: String,
    },

    /// Cleanup orphaned tar slot artifacts or a specific slot
    Cleanup {
        /// Optional package name
        package: Option<String>,
        /// Optional slot name (requires package)
        slot: Option<String>,
    },
}

/// App configuration subcommands
#[derive(Subcommand, Debug)]
pub enum AppConfigAction {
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

#[cfg(test)]
mod tests;

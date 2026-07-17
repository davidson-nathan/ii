use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

pub mod commands;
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
    /// No root privileges are needed — packages are installed to user directories.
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

/// Main commands for ii
#[derive(Subcommand, Debug)]
pub enum Commands {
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
        ///   ii refresh sys:     — Refresh only native package manager cache
        ///   ii refresh deb:     — Refresh only DEB repositories
        ///   ii refresh tar:     — Refresh only tarball repositories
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
    ///   ii ru          — Refresh all repos, then update all packages
    ///   ii ru sys:     — Refresh native cache, then update sys packages
    ///   ii ru deb:     — Refresh DEB repos, then update DEB packages
    ///   ii ru tar:     — Refresh tar repos, then update tar packages
    ///   ii ru git:     — Update git packages (no repo refresh needed)
    Ru {
        /// Optional type filter (e.g., sys:, git:, deb:, rpm:, zst:, tar:, app:, fpk:)
        type_filter: Option<String>,
    },

    /// Show operation history
    #[command(alias = "log")]
    History {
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
        ///   ii list           — List all packages
        ///   ii list sys:      — List only native/system packages
        ///   ii list git:      — List only git-installed packages
        ///   ii list deb:      — List only DEB packages
        ///   ii list rpm:      — List only RPM packages
        ///   ii list tar:      — List only tarball packages
        ///   ii list app:      — List only AppImage packages
        ///   ii list fpk:      — List only Flatpak packages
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
mod tests {
    use super::*;

    #[test]
    fn test_cli_parsing() {
        let cli = Cli::parse_from(["ii", "install", "vim", "curl"]);
        match cli.command.expect("command should parse") {
            Commands::Install { packages, .. } => {
                assert_eq!(packages, vec!["vim", "curl"]);
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_install_git_flags_parsing() {
        let cli = Cli::parse_from([
            "ii",
            "install",
            "git:https://github.com/sharkdp/bat",
            "--format",
            "tar.gz",
            "--asset",
            "bat-v0.24.0-x86_64-unknown-linux-gnu.tar.gz",
            "--prerelease",
            "--version",
            "v0.24.0",
            "--arch",
            "x86_64",
            "--libc",
            "gnu",
        ]);

        match cli.command.unwrap() {
            Commands::Install {
                packages,
                format,
                asset,
                prerelease,
                version,
                arch,
                libc,
                component: _,
                link_all: _,
                desktop: _,
                cli: _,
                name: _,
            } => {
                assert_eq!(packages, vec!["git:https://github.com/sharkdp/bat"]);
                assert_eq!(format, Some("tar.gz".to_string()));
                assert_eq!(
                    asset,
                    Some("bat-v0.24.0-x86_64-unknown-linux-gnu.tar.gz".to_string())
                );
                assert!(prerelease);
                assert_eq!(version, Some("v0.24.0".to_string()));
                assert_eq!(arch, Some("x86_64".to_string()));
                assert_eq!(libc, Some("gnu".to_string()));
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_install_git_asset_index_parsing() {
        let cli = Cli::parse_from([
            "ii",
            "install",
            "git:https://github.com/sharkdp/bat",
            "--asset",
            "2",
        ]);

        match cli.command.unwrap() {
            Commands::Install { asset, .. } => {
                assert_eq!(asset, Some("2".to_string()));
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_global_prompt_flags_parsing() {
        let cli = Cli::parse_from(["ii", "--yes", "--no-confirm", "update"]);
        assert!(cli.yes);
        assert!(cli.no_confirm);
        match cli.command.unwrap() {
            Commands::Update { packages } => {
                assert!(packages.is_empty());
            }
            _ => panic!("Expected Update command"),
        }
    }

    #[test]
    fn test_global_theme_flag_parsing() {
        let cli = Cli::parse_from(["ii", "--theme", "dark", "update"]);
        assert_eq!(cli.theme, Some("dark".to_string()));
        match cli.command.unwrap() {
            Commands::Update { packages } => {
                assert!(packages.is_empty());
            }
            _ => panic!("Expected Update command"),
        }
    }

    #[test]
    fn test_global_debug_flags_parsing() {
        let cli = Cli::parse_from([
            "ii",
            "--debug",
            "--debug-log",
            "/tmp/ii-debug.log",
            "update",
        ]);
        assert!(cli.debug);
        assert_eq!(cli.debug_log, Some("/tmp/ii-debug.log".to_string()));
    }

    #[test]
    fn test_global_debug_flags_parse_after_subcommand() {
        let cli = Cli::parse_from([
            "ii",
            "install",
            "git:https://github.com/sharkdp/bat",
            "--debug-log",
            "tmp.log",
        ]);

        assert_eq!(cli.debug_log, Some("tmp.log".to_string()));
        match cli.command.unwrap() {
            Commands::Install { packages, .. } => {
                assert_eq!(packages, vec!["git:https://github.com/sharkdp/bat"]);
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_update_specific_package_parsing() {
        let cli = Cli::parse_from(["ii", "update", "ii"]);
        match cli.command.unwrap() {
            Commands::Update { packages } => {
                assert_eq!(packages, vec!["ii"]);
            }
            _ => panic!("Expected Update command"),
        }
    }

    #[test]
    fn test_run_background_short_flag_parsing() {
        let cli = Cli::parse_from(["ii", "run", "firefox@nightly", "-b"]);
        match cli.command.unwrap() {
            Commands::Run {
                package,
                slot,
                background,
            } => {
                assert_eq!(package, "firefox@nightly");
                assert_eq!(slot, None);
                assert!(background);
            }
            _ => panic!("Expected Run command"),
        }
    }

    #[test]
    fn test_run_background_long_flag_parsing() {
        let cli = Cli::parse_from(["ii", "run", "firefox", "--slot", "nightly", "--background"]);
        match cli.command.unwrap() {
            Commands::Run {
                package,
                slot,
                background,
            } => {
                assert_eq!(package, "firefox");
                assert_eq!(slot.as_deref(), Some("nightly"));
                assert!(background);
            }
            _ => panic!("Expected Run command"),
        }
    }

    #[test]
    fn test_run_background_defaults_to_false() {
        let cli = Cli::parse_from(["ii", "run", "firefox"]);
        match cli.command.unwrap() {
            Commands::Run { background, .. } => {
                assert!(!background);
            }
            _ => panic!("Expected Run command"),
        }
    }

    #[test]
    fn test_shortcut_install_parsing() {
        let args = crate::cli::shortcuts::expand_args(["ii", "git:https://github.com/sharkdp/bat"]);
        let cli = Cli::parse_from(args);
        match cli.command.unwrap() {
            Commands::Install { packages, .. } => {
                assert_eq!(packages, vec!["git:https://github.com/sharkdp/bat"]);
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_shortcut_install_keeps_global_options_after_package() {
        let args = crate::cli::shortcuts::expand_args(["ii", "firefox", "--slot", "nightly"]);
        let cli = Cli::parse_from(args);
        assert_eq!(cli.slot.as_deref(), Some("nightly"));
        match cli.command.unwrap() {
            Commands::Install { packages, .. } => {
                assert_eq!(packages, vec!["firefox"]);
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_shortcut_spaced_git_prefix_parsing() {
        // `ii git: opencode` must round-trip to install git:opencode.
        let args = crate::cli::shortcuts::expand_args(["ii", "git:", "opencode"]);
        let cli = Cli::parse_from(args);
        match cli.command.unwrap() {
            Commands::Install { packages, .. } => {
                assert_eq!(packages, vec!["git:opencode"]);
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_shortcut_spaced_multi_package_parsing() {
        // `ii git: opencode other-pkg` must round-trip to a multi-package
        // install where only the first package gets the prefix joined on.
        let args = crate::cli::shortcuts::expand_args(["ii", "git:", "opencode", "other-pkg"]);
        let cli = Cli::parse_from(args);
        match cli.command.unwrap() {
            Commands::Install { packages, .. } => {
                assert_eq!(packages, vec!["git:opencode", "other-pkg"]);
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_shortcut_spaced_deb_prefix_parsing() {
        let args = crate::cli::shortcuts::expand_args(["ii", "deb:", "pkg1", "pkg2"]);
        let cli = Cli::parse_from(args);
        match cli.command.unwrap() {
            Commands::Install { packages, .. } => {
                assert_eq!(packages, vec!["deb:pkg1", "pkg2"]);
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_shortcut_spaced_right_prefix_parsing() {
        // `:tar pkg` must round-trip to install :tarpkg.
        let args = crate::cli::shortcuts::expand_args(["ii", ":tar", "pkg"]);
        let cli = Cli::parse_from(args);
        match cli.command.unwrap() {
            Commands::Install { packages, .. } => {
                assert_eq!(packages, vec![":tarpkg"]);
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_shortcut_spaced_prefix_keeps_trailing_global_option() {
        let args =
            crate::cli::shortcuts::expand_args(["ii", "git:", "opencode", "--slot", "nightly"]);
        let cli = Cli::parse_from(args);
        assert_eq!(cli.slot.as_deref(), Some("nightly"));
        match cli.command.unwrap() {
            Commands::Install { packages, .. } => {
                assert_eq!(packages, vec!["git:opencode"]);
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_shortcut_bare_git_prefix_still_expands_to_ru() {
        // `ii git:` (no following positional) must still expand to `ru git:`.
        let args = crate::cli::shortcuts::expand_args(["ii", "git:"]);
        let cli = Cli::parse_from(args);
        match cli.command.unwrap() {
            Commands::Ru { type_filter } => {
                assert_eq!(type_filter.as_deref(), Some("git:"));
            }
            _ => panic!("Expected Ru command"),
        }
    }

    #[test]
    fn test_repo_add_parsing() {
        let cli = Cli::parse_from([
            "ii",
            "repo",
            "add",
            "deb",
            "my-repo",
            "https://example.com/repo",
            "--dist",
            "jammy",
            "--component",
            "main",
        ]);
        match cli.command.unwrap() {
            Commands::Repo { action } => match action {
                RepoAction::Add {
                    repo_type,
                    name,
                    url,
                    dist,
                    component,
                    extra_args,
                    ..
                } => {
                    assert_eq!(repo_type, RepoTypeArg::Deb);
                    assert_eq!(name, "my-repo");
                    assert_eq!(url, "https://example.com/repo");
                    assert_eq!(dist, Some("jammy".to_string()));
                    assert_eq!(component, Some("main".to_string()));
                    assert!(extra_args.is_empty());
                }
                _ => panic!("Expected Add action"),
            },
            _ => panic!("Expected Repo command"),
        }
    }

    #[test]
    fn test_repo_add_parsing_positional() {
        let cli = Cli::parse_from([
            "ii",
            "repo",
            "add",
            "deb",
            "my-repo",
            "https://example.com/repo",
            "jammy",
            "main",
        ]);
        match cli.command.unwrap() {
            Commands::Repo { action } => match action {
                RepoAction::Add {
                    repo_type,
                    name,
                    url,
                    dist,
                    component,
                    extra_args,
                    ..
                } => {
                    assert_eq!(repo_type, RepoTypeArg::Deb);
                    assert_eq!(name, "my-repo");
                    assert_eq!(url, "https://example.com/repo");
                    assert_eq!(dist, None);
                    assert_eq!(component, None);
                    assert_eq!(extra_args, vec!["jammy", "main"]);
                }
                _ => panic!("Expected Add action"),
            },
            _ => panic!("Expected Repo command"),
        }
    }

    #[test]
    fn test_repo_add_parsing_with_key_url_and_no_key_flag() {
        let cli = Cli::parse_from([
            "ii",
            "repo",
            "add",
            "rpm",
            "signed-rpm",
            "https://example.com/rpm",
            "--key-url",
            "https://example.com/keys/rpm.asc",
            "--no-key",
        ]);
        match cli.command.unwrap() {
            Commands::Repo { action } => match action {
                RepoAction::Add {
                    repo_type,
                    name,
                    url,
                    key_url,
                    no_key,
                    ..
                } => {
                    assert_eq!(repo_type, RepoTypeArg::Rpm);
                    assert_eq!(name, "signed-rpm");
                    assert_eq!(url, "https://example.com/rpm");
                    assert_eq!(
                        key_url,
                        Some("https://example.com/keys/rpm.asc".to_string())
                    );
                    assert!(no_key);
                }
                _ => panic!("Expected Add action"),
            },
            _ => panic!("Expected Repo command"),
        }
    }

    #[test]
    fn test_repo_add_tarball_parsing_with_install_path_and_archive_type() {
        let cli = Cli::parse_from([
            "ii",
            "repo",
            "add",
            "tarball",
            "tools",
            "https://example.com/tarballs",
            "--archive-type",
            "tar.xz",
            "--install-path",
            "/opt/ii/apps",
        ]);
        match cli.command.unwrap() {
            Commands::Repo { action } => match action {
                RepoAction::Add {
                    repo_type,
                    name,
                    url,
                    archive_type,
                    install_path,
                    ..
                } => {
                    assert_eq!(repo_type, RepoTypeArg::Tarball);
                    assert_eq!(name, "tools");
                    assert_eq!(url, "https://example.com/tarballs");
                    assert_eq!(archive_type, Some("tar.xz".to_string()));
                    assert_eq!(install_path, Some("/opt/ii/apps".to_string()));
                }
                _ => panic!("Expected Add action"),
            },
            _ => panic!("Expected Repo command"),
        }
    }

    #[test]
    fn test_history_parsing() {
        let cli = Cli::parse_from(["ii", "history", "--limit", "20"]);
        match cli.command.unwrap() {
            Commands::History {
                limit,
                package,
                operation,
                source,
            } => {
                assert_eq!(limit, Some(20));
                assert!(package.is_none());
                assert!(operation.is_none());
                assert!(source.is_none());
            }
            _ => panic!("Expected History command"),
        }
    }

    #[test]
    fn test_history_filter_parsing() {
        let cli = Cli::parse_from([
            "ii",
            "history",
            "--package",
            "bat",
            "--operation",
            "install",
            "--source",
            "git-github",
        ]);

        match cli.command.unwrap() {
            Commands::History {
                limit,
                package,
                operation,
                source,
            } => {
                assert!(limit.is_none());
                assert_eq!(package.as_deref(), Some("bat"));
                assert_eq!(operation.as_deref(), Some("install"));
                assert_eq!(source.as_deref(), Some("git-github"));
            }
            _ => panic!("Expected History command"),
        }
    }

    #[test]
    fn test_cleanup_parsing() {
        let cli = Cli::parse_from(["ii", "cleanup", "--expired", "--downloads"]);
        match cli.command.unwrap() {
            Commands::Cleanup {
                all,
                expired,
                downloads,
                git,
                repo,
            } => {
                assert!(!all);
                assert!(expired);
                assert!(downloads);
                assert!(!git);
                assert!(!repo);
            }
            _ => panic!("Expected Cleanup command"),
        }
    }

    #[test]
    fn test_cross_remove_parsing() {
        let cli = Cli::parse_from(["ii", "cross", "remove", "vscode"]);
        match cli.command.unwrap() {
            Commands::Cross { action } => match action {
                CrossAction::Remove { packages } => {
                    assert_eq!(packages, vec!["vscode"]);
                }
                _ => panic!("Expected Cross remove action"),
            },
            _ => panic!("Expected Cross command"),
        }
    }

    #[test]
    fn test_list_parsing() {
        let cli = Cli::parse_from(["ii", "list"]);
        match cli.command.unwrap() {
            Commands::List {
                type_filter,
                name,
                updates,
                slots,
            } => {
                assert!(type_filter.is_none());
                assert!(name.is_none());
                assert!(!updates);
                assert!(!slots);
            }
            _ => panic!("Expected List command"),
        }
    }

    #[test]
    fn test_list_with_filter_parsing() {
        let cli = Cli::parse_from(["ii", "list", "git:"]);
        match cli.command.unwrap() {
            Commands::List {
                type_filter,
                name,
                updates,
                slots,
            } => {
                assert_eq!(type_filter, Some("git:".to_string()));
                assert!(name.is_none());
                assert!(!updates);
                assert!(!slots);
            }
            _ => panic!("Expected List command"),
        }
    }

    #[test]
    fn test_list_with_name_filter_parsing() {
        let cli = Cli::parse_from(["ii", "list", "--name", "firefox"]);
        match cli.command.unwrap() {
            Commands::List {
                type_filter,
                name,
                updates,
                slots,
            } => {
                assert!(type_filter.is_none());
                assert_eq!(name, Some("firefox".to_string()));
                assert!(!updates);
                assert!(!slots);
            }
            _ => panic!("Expected List command"),
        }
    }

    #[test]
    fn test_list_with_multiple_filters_parsing() {
        let cli = Cli::parse_from([
            "ii",
            "list",
            "tar:",
            "--name",
            "vscode",
            "--updates",
            "--slots",
        ]);
        match cli.command.unwrap() {
            Commands::List {
                type_filter,
                name,
                updates,
                slots,
            } => {
                assert_eq!(type_filter, Some("tar:".to_string()));
                assert_eq!(name, Some("vscode".to_string()));
                assert!(updates);
                assert!(slots);
            }
            _ => panic!("Expected List command"),
        }
    }

    #[test]
    fn test_cross_install_parsing_preserves_all_cross_package_prefixes() {
        let cli = Cli::parse_from([
            "ii",
            "cross",
            "install",
            "deb:curl",
            "rpm:nginx",
            "tar:vscode",
            "tarball:zed",
        ]);
        match cli.command.unwrap() {
            Commands::Cross { action } => match action {
                CrossAction::Install { packages, .. } => {
                    assert_eq!(
                        packages,
                        vec!["deb:curl", "rpm:nginx", "tar:vscode", "tarball:zed"]
                    );
                }
                _ => panic!("Expected Cross install action"),
            },
            _ => panic!("Expected Cross command"),
        }
    }

    #[test]
    fn test_undo_parsing() {
        let cli = Cli::parse_from(["ii", "undo", "5"]);
        match cli.command.unwrap() {
            Commands::Undo { id } => {
                assert_eq!(id, Some(5));
            }
            _ => panic!("Expected Undo command"),
        }
    }

    #[test]
    fn test_undo_without_id_parsing() {
        let cli = Cli::parse_from(["ii", "undo"]);
        match cli.command.unwrap() {
            Commands::Undo { id } => {
                assert_eq!(id, None);
            }
            _ => panic!("Expected Undo command"),
        }
    }

    #[test]
    fn test_redo_parsing() {
        let cli = Cli::parse_from(["ii", "redo", "5"]);
        match cli.command.unwrap() {
            Commands::Redo { id } => {
                assert_eq!(id, Some(5));
            }
            _ => panic!("Expected Redo command"),
        }
    }
}

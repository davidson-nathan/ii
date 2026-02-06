use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

pub mod render;
pub mod commands;
pub mod prompts;
pub mod theme;


/// CLI argument parser for ii
#[derive(Parser, Debug)]
#[command(name = "ii")]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    /// Loading animation type (dots, moon, bar, rainbow, bouncing, typing, pacman, snake, moving_dots, random)
    #[arg(short, long, value_name = "ANIMATION", default_value = "bar")]
    pub animation: String,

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

    /// Dry run mode (show commands without executing)
    #[arg(long)]
    pub dry_run: bool,

    /// Force system-wide mode (requires root/sudo)
    ///
    /// This flag forces system-wide installation for all package types.
    /// Note: Native packages always require system-wide mode.
    /// Flatpak and AppImage prefer user-local mode.
    #[arg(long)]
    pub system: bool,

    /// Force user-local mode (no sudo required)
    ///
    /// This flag forces user-local installation for supported package types.
    /// Note: Not valid for native packages (apt/pacman/dnf).
    /// Supported for: Flatpak, AppImage, Tarball, Build, Cross-distro.
    #[arg(long)]
    pub user: bool,

    #[command(subcommand)]
    pub command: Commands,
}

/// Main commands for ii
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Install one or more packages
    Install { packages: Vec<String> },

    /// Remove one or more packages
    Remove { packages: Vec<String> },

    /// Purge one or more packages (remove including configuration files)
    Purge { packages: Vec<String> },

    /// Update all packages
    Update,

    /// Refresh package manager cache
    Refresh,

    /// Refresh and install
    Ri { packages: Vec<String> },

    /// Show operation history
    History {
        #[arg(short, long)]
        limit: Option<usize>,
    },

    /// Undo an operation
    Undo { id: i64 },

    /// Repository management
    Repo {
        #[command(subcommand)]
        action: RepoAction,
    },

    /// Cross-distro package management (install packages from DEB/RPM/tarball repos)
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
    Search {
        /// Package name to search for
        package: String,
    },

    /// Internal worker process (Hidden)
    ///
    /// This command is used internally by ii to run unprivileged tasks.
    /// Do not use directly.
    #[command(hide = true)]
    InternalWorker {
        #[command(subcommand)]
        task: WorkerTask,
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
}

/// Repository subcommands
#[derive(Subcommand, Debug)]
pub enum RepoAction {
    /// Add a repository
    ///
    /// For DEB repos, you can specify dist and component either as positional arguments
    /// after the URL, or using --dist and --component flags:
    ///   ii repo add deb my-repo https://example.com/repo jammy main
    ///   ii repo add deb my-repo https://example.com/repo --dist jammy --component main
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
}

/// Cross-distro subcommands
#[derive(Subcommand, Debug)]
pub enum CrossAction {
    /// List all installed cross-distro packages and their update status
    List,

    /// Refresh metadata from all configured repositories (DEB/RPM metadata, tarball latest versions)
    Refresh,

    /// Update a specific cross-distro package
    Update {
        /// Package name to update
        package: Option<String>,
    },

    /// Search for a package in configured repositories
    Search {
        /// Package name to search for
        package: String,
    },

    /// Install a package from configured repositories
    ///
    /// Packages can be specified with a prefix to explicitly select the repository type:
    ///   - rpm:package-name  - Search only RPM repositories
    ///   - deb:package-name  - Search only DEB repositories
    ///   - tar:package-name  - Search only tarball repositories
    ///   - package-name      - Search all repository types (default)
    ///
    /// Examples:
    ///   ii cross install vim              - Search all repos for vim
    ///   ii cross install rpm:nginx        - Search only RPM repos for nginx
    ///   ii cross install deb:curl         - Search only DEB repos for curl
    Install {
        /// Package(s) to install (with optional rpm:/deb:/tar: prefix)
        packages: Vec<String>,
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
        let cli = Cli::parse_from(&["ii", "install", "vim", "curl"]);
        match cli.command {
            Commands::Install { packages } => {
                assert_eq!(packages, vec!["vim", "curl"]);
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_repo_add_parsing() {
        let cli = Cli::parse_from(&[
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
        match cli.command {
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
        let cli = Cli::parse_from(&[
            "ii",
            "repo",
            "add",
            "deb",
            "my-repo",
            "https://example.com/repo",
            "jammy",
            "main",
        ]);
        match cli.command {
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
    fn test_history_parsing() {
        let cli = Cli::parse_from(&["ii", "history", "--limit", "20"]);
        match cli.command {
            Commands::History { limit } => {
                assert_eq!(limit, Some(20));
            }
            _ => panic!("Expected History command"),
        }
    }

    #[test]
    fn test_undo_parsing() {
        let cli = Cli::parse_from(&["ii", "undo", "5"]);
        match cli.command {
            Commands::Undo { id } => {
                assert_eq!(id, 5);
            }
            _ => panic!("Expected Undo command"),
        }
    }
}

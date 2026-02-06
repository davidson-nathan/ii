//! ii - Install It - Universal Package Manager Library
//!
//! This library provides functionality for managing packages across different
//! Linux distributions with support for foreign repositories and package building.

pub mod archive_inspector;
pub mod builder;
pub mod cli;
pub mod commands;
pub mod config;
pub mod cross_refresher;
pub mod cross_updater;
pub mod distro;
pub mod download;
pub mod error;
pub mod gpg;
pub mod history;
pub mod install_mode;
pub mod loading;
pub mod package_manager;
pub mod package_type;
pub mod rate_limiter;
pub mod repo;
pub mod sandbox;
pub mod security;
pub mod traits;
pub mod transaction;
pub mod validation;
pub mod worker;

pub use builder::{MakepkgBuilder, PkgBuildGenerator};
pub use cli::{Cli, Commands, RepoAction, RepoTypeArg};
pub use config::{Config, ConfigMode, RepoConfig, RepoType};
pub use cross_refresher::{CrossRefresher, RefreshDetail, RefreshResult, VersionCache};
pub use cross_updater::{CrossUpdater, UpdateInfo, UpdateResult};
pub use distro::Distro;
pub use error::{IiError, Result};
pub use history::{Action, History, VersionCompare};
pub use install_mode::InstallContext;
pub use loading::{AsyncLoadingAnimator, LoadingAnimation, LoadingAnimator};
pub use package_manager::PackageManagerExecutor;
pub use package_type::{InstallMode, PackageType};
pub use rate_limiter::{RateLimiter, RateLimiterConfig, RateLimitPermit};
pub use repo::manager::{PackageInfo, RepoManager};

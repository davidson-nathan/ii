//! ii - Install It
//!
//! A unified package management interface for Linux.

pub mod builder;
pub mod cli;

pub mod config;
pub mod sandbox;
pub mod security;
pub mod traits;
pub mod validation;
pub mod worker;

// Version module - values come from git at build time (feature `generated`)
// or from a static fallback in src/ii_version.rs for plain cargo builds.
mod ii_version;

// Re-export version constants for use throughout the crate
pub use ii_version::{BUILDDATE, COMMIT, VERSION};

pub mod app;
pub mod backends;
pub mod core;
pub mod infra;

// Test utilities - only compiled during testing
#[cfg(test)]
pub mod test_utils;

// Re-export CLI types
pub use cli::{
    Cli, Commands, ConfigAction, CustomizeAction, FixAction, HistoryAction, LanguageAction,
    RepoAction, RepoTypeArg, RuntimeOverrides,
};

// Re-export output API
pub use crate::cli::output::{
    blank, debug, error, header, info, key_value, list_item, print, printn, separator, success,
    verbose, warning,
};
pub use crate::cli::output::{Output, OutputStyle, Verbosity};

// Re-export core types
pub use crate::app::common::refresher::{
    CrossRefresher, RefreshDetail, RefreshResult, VersionCache,
};
pub use crate::app::common::updater::{CrossUpdater, UpdateInfo, UpdateResult};
pub use backends::cross::manager::RepoManager;
pub use backends::native::detect::Distro;
pub use backends::native::PackageManagerExecutor;
pub use builder::MakepkgBuilder;
pub use config::{Config, ConfigMode, RepoConfig, RepoType};
pub use core::cache::{parse_duration, parse_size, CacheConfig, CacheManager};
pub use core::errors::{IiError, Result};
pub use core::history::{Action, History, VersionCompare};
pub use core::models::install_mode::InstallContext;
pub use core::models::package::InstallMode;
pub use core::models::package::PackageType;
pub use core::models::package_info::PackageInfo;
pub use infra::progress::animations::{AsyncLoadingAnimator, LoadingAnimation, LoadingAnimator};
pub use infra::rate_limit::{RateLimitPermit, RateLimiter, RateLimiterConfig};

pub mod self_manage;

pub mod release_verify;

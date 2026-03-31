//! ii - Install It - Universal Package Manager Library
//!
//! This library provides functionality for managing packages across different
//! Linux distributions with support for foreign repositories and package building.

// pub mod archive_inspector; // moved to infra
pub mod builder;
pub mod cli;

pub mod config;
// pub mod cross_refresher; // moved to app/refresher
// pub mod cross_updater; // moved to app/updater
// pub mod distro; // moved to backends/native/detect
// pub mod package_manager; // moved to backends/native
// pub mod repo; // moved to backends/cross
// pub mod loading; // moved to cli/render/progress
pub mod sandbox;
pub mod security;
pub mod traits;
// pub mod transaction; // moved to core
pub mod validation;
pub mod worker;

// Version module - auto-generated from git tags at build time
mod ii_version;

// Re-export version constants for use throughout the crate
pub use ii_version::{BUILD_DATE, COMMIT, NUMERIC_VERSION, VERSION};

pub mod app;
pub mod backends;
pub mod core;
pub mod infra;

// Test utilities - only compiled during testing
#[cfg(test)]
pub mod test_utils;

// Re-export CLI types
pub use cli::{Cli, Commands, RepoAction, RepoTypeArg, TarAction};

// Re-export output API
pub use crate::cli::output::{
    blank, debug, error, header, info, key_value, list_item, print, printn, separator, success,
    verbose, warning,
};
pub use crate::cli::output::{Output, OutputStyle, Verbosity};

// Re-export core types
pub use crate::app::refresher::{CrossRefresher, RefreshDetail, RefreshResult, VersionCache};
pub use crate::app::updater::{CrossUpdater, UpdateInfo, UpdateResult};
pub use backends::cross::manager::{PackageInfo, RepoManager};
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
pub use infra::loading_animations::{AsyncLoadingAnimator, LoadingAnimation, LoadingAnimator};
pub use infra::rate_limit::{RateLimitPermit, RateLimiter, RateLimiterConfig};

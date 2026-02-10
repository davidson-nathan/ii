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

pub mod backends;
pub mod core;
pub mod infra;
pub mod app;

pub use builder::{MakepkgBuilder, PkgBuildGenerator};
pub use cli::{Cli, Commands, RepoAction, RepoTypeArg};
pub use config::{Config, ConfigMode, RepoConfig, RepoType};
pub use crate::app::refresher::{CrossRefresher, RefreshDetail, RefreshResult, VersionCache};
pub use crate::app::updater::{CrossUpdater, UpdateInfo, UpdateResult};
pub use backends::native::detect::Distro;
pub use core::errors::{IiError, Result};
pub use core::history::{Action, History, VersionCompare};
pub use core::models::install_mode::InstallContext;
pub use infra::loading_animations::{AsyncLoadingAnimator, LoadingAnimation, LoadingAnimator};
pub use backends::native::PackageManagerExecutor;
pub use core::models::package::InstallMode;
pub use core::models::package::PackageType;
pub use infra::rate_limit::{RateLimiter, RateLimiterConfig, RateLimitPermit};
pub use backends::cross::manager::{PackageInfo, RepoManager};

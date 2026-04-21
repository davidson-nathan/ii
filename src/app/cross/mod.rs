//! Cross-distro package management module
//!
//! This module provides functionality for managing cross-distro packages,
//! supporting DEB, RPM, tarball, and Git release packages across different
//! Linux distributions.

// Re-export all public types and functions from submodules

pub mod backends;
pub mod helpers;
pub mod install;
pub mod output;
pub mod remove;
pub mod repos;
pub mod tarball;
pub mod types;
pub mod undo;

// Re-export commonly used types
pub use types::{DirectInstallOptions, PackageFormat, TarballInstallResult, TarballLocations};

// Re-export installation functions
pub use install::{
    cross_spinner_options, details_for_cross_install, find_package_in_repos, install_cross_package,
    install_cross_package_direct, install_cross_package_direct_internal_with_desktop,
    install_cross_packages, parse_package_spec, source_from_pkg_type, source_from_repo_type,
};

// Re-export removal functions
pub use remove::remove_cross_package_direct;

// Re-export repository management functions
pub use repos::{
    add_cross_repo, disable_cross_repo, enable_cross_repo, list_cross_repos, remove_cross_repo,
};

// Re-export undo handler
pub use undo::CrossUndoHandler;

// Re-export output types
pub use output::{
    CrossInstallOutput, CrossInstallSummary, CrossPackageType, DebInstallInfo, DebInstallOutput,
    RpmInstallInfo, RpmInstallOutput, TarballInstallInfo, TarballInstallOutput,
};

// Re-export tarball functions
pub use tarball::{
    extract_tarball_with_progress, install_tarball_direct, install_tarball_direct_with_desktop,
    resolve_install_root,
};

// Re-export backend modules
pub use backends::*;

// Re-export helper functions
pub use helpers::{
    check_and_fix_chromium_sandbox, choose_git_release_asset, find_best_executable,
    find_package_in_repos as cross_find_package_in_repos, generate_pkgbuild_for_cross,
    is_likely_gui_app, make_binaries_executable, make_file_executable, prompt_for_desktop_creation,
    repo_type_for_history, repo_types_match, smart_capitalize, synthetic_git_repo_config,
    write_desktop_entry, write_launcher_script,
};

// Maintain backward compatibility with the original cross_install module
// This allows existing code to use `crate::app::cross::` paths
pub use backends as cross_backends;
pub use install as cross_install;
pub use output as cross_output;
pub use remove as cross_remove;
pub use repos as cross_repos;
pub use tarball as cross_tarball;
pub use types as cross_types;
pub use undo as cross_undo;

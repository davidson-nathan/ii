//! Cross-distro package management module
//!
//! This module provides functionality for managing cross-distro packages,
//! supporting DEB, RPM, tarball, and Git release packages across different
//! Linux distributions.

// Re-export all public types and functions from submodules

pub mod types;
pub mod install;
pub mod remove;
pub mod repos;
pub mod undo;
pub mod output;
pub mod tarball;
pub mod backends;
pub mod helpers;

// Re-export commonly used types
pub use types::{
    DirectInstallOptions, PackageFormat, TarballInstallResult, TarballLocations,
};

// Re-export installation functions
pub use install::{
    install_cross_packages, install_cross_package, install_cross_package_direct, parse_package_spec,
    source_from_pkg_type, source_from_repo_type, details_for_cross_install,
    cross_spinner_options, find_package_in_repos, install_cross_package_direct_internal_with_desktop,
};

// Re-export removal functions
pub use remove::remove_cross_package_direct;

// Re-export repository management functions
pub use repos::{
    add_cross_repo, remove_cross_repo, list_cross_repos,
    enable_cross_repo, disable_cross_repo,
};

// Re-export undo handler
pub use undo::CrossUndoHandler;

// Re-export output types
pub use output::{
    DebInstallInfo, DebInstallOutput,
    RpmInstallInfo, RpmInstallOutput,
    TarballInstallInfo, TarballInstallOutput,
    CrossPackageType, CrossInstallSummary, CrossInstallOutput,
};

// Re-export tarball functions
pub use tarball::{
    install_tarball_direct, extract_tarball_with_progress, resolve_install_root,
    install_tarball_direct_with_desktop,
};

// Re-export backend modules
pub use backends::*;

// Re-export helper functions
pub use helpers::{
    choose_git_release_asset, check_and_fix_chromium_sandbox, find_best_executable,
    make_binaries_executable, make_file_executable, smart_capitalize, synthetic_git_repo_config,
    is_likely_gui_app, prompt_for_desktop_creation, repo_types_match,
    write_desktop_entry, write_launcher_script, generate_pkgbuild_for_cross, repo_type_for_history,
    find_package_in_repos as cross_find_package_in_repos,
};

// Maintain backward compatibility with the original cross_install module
// This allows existing code to use `crate::app::cross::` paths
pub use install as cross_install;
pub use remove as cross_remove;
pub use repos as cross_repos;
pub use types as cross_types;
pub use undo as cross_undo;
pub use output as cross_output;
pub use tarball as cross_tarball;
pub use backends as cross_backends;

//! Git module for managing git-based package installations.
//!
//! This module provides functionality for installing, updating, and removing
//! packages from git repositories (GitHub and GitLab). It handles release fetching,
//! asset selection, and metadata management.

mod output;
mod releases;
mod remove;
mod types;
mod undo;
mod update;

pub mod install;

// Re-export public types from types module
pub use types::{
    Architecture, AssetFormat, FormatSelector, GitAsset, GitHubClient, GitInstallOptions,
    GitLabClient, GitPlatform, GitRelease, GitReleaseClient, GitTarget, Libc, OperatingSystem,
};

// Re-export public functions from releases module
pub use releases::{
    build_http_client, compare_versions, default_format_preference, detect_architecture,
    detect_format, detect_libc, detect_operating_system, encode_gitlab_project,
    extract_architecture, extract_libc, extract_operating_system, github_token, is_prerelease_tag,
    parse_git_target, parse_rate_limit_delay, show_github_token_hint_once,
};

// Re-export public functions from remove module
pub use remove::remove_git_package;

// Re-export install function from install module
pub use install::{
    create_symlink, extract_archive, find_executable, fix_chromium_sandbox,
    install_git_release_package_direct, update_git_appimage, update_git_tarball,
    write_desktop_entry,
};

// Re-export public types and functions from update module
pub use update::{update_git_package, GitUndoHandler, LatestGitRelease, UpdateChecker};

// Re-export public types from undo module (for backwards compatibility)
pub use undo::{create_git_undo_handler, UndoHandlerImpl};

// Re-export public types from output module
pub use output::{GitInstallSummary, GitOutput};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_re_exports_are_accessible() {
        // Verify that key types are accessible
        let _target: GitTarget = parse_git_target("git:https://github.com/test/repo").unwrap();
        let _format = AssetFormat::TarGz;
        let _arch = Architecture::X86_64;
        let _libc = Libc::Gnu;
        let _os = OperatingSystem::Linux;
    }
}

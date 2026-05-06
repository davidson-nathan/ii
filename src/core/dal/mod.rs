//! Data Access Layer for repositories and keys
//!
//! This module provides high-level abstractions for managing repositories
//! and GPG keys with proper referential integrity.

// ============================================================================
// Package repositories (schema v5)
// ============================================================================
pub mod package_repository;
pub mod git_package_details_repository;
pub mod tar_package_details_repository;
pub mod url_package_details_repository;
pub mod package_binary_repository;
pub mod package_desktop_entry_repository;
pub mod package_file_repository;

// Re-export models from models directory
pub use crate::core::models::{
    Package, PackageBinary, PackageDesktopEntry, PackageFile, PackageStatus,
    PackageWithDetails, SourceType, InstallMode, FileType,
    GitPackageDetails, TarPackageDetails, UrlPackageDetails,
};

// Re-export repositories
pub use package_repository::PackageRepository;
pub use git_package_details_repository::GitPackageDetailsRepository;
pub use tar_package_details_repository::TarPackageDetailsRepository;
pub use url_package_details_repository::UrlPackageDetailsRepository;
pub use package_binary_repository::PackageBinaryRepository;
pub use package_desktop_entry_repository::PackageDesktopEntryRepository;
pub use package_file_repository::PackageFileRepository;

// ============================================================================
// Legacy modules (repositories, keys, sync)
// ============================================================================
pub mod key;
pub mod repository;
pub mod sync;
pub mod utils;

// Re-export legacy managers
pub use key::KeyManager;
pub use repository::RepositoryManager;
pub use sync::ConfigSync;
pub use utils::{parse_datetime, parse_optional_datetime};

// Re-export from models module
pub use crate::core::models::{Key, Repository, RepositoryKey};

// ============================================================================
// Schema
// ============================================================================
pub use crate::core::schema::{SchemaManager, SCHEMA_VERSION};

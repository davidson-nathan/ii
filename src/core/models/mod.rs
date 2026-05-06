pub mod app_config;
pub mod install_mode;
pub mod package;
pub mod package_data;
pub mod package_info;

// Re-export v5 models
pub use package_data::{
    FileType, GitPackageDetails, InstallMode, Key, Package, PackageBinary, PackageDesktopEntry,
    PackageFile, PackageStatus, PackageWithDetails, Repository, RepositoryKey, SourceType,
    TarPackageDetails, UrlPackageDetails,
};

pub mod app_config;
pub mod install_mode;
pub mod package;
pub mod package_info;
pub mod package_data;

// Re-export v5 models
pub use package_data::{
    Package, PackageBinary, PackageDesktopEntry, PackageFile, PackageStatus,
    PackageWithDetails, SourceType, InstallMode, FileType,
    GitPackageDetails, TarPackageDetails, UrlPackageDetails,
    Repository, Key, RepositoryKey,
};


pub mod app_config;
pub mod install_mode;
pub mod package;
pub mod package_data;
pub mod package_info;

// Re-export v5 models
pub use package_data::{
    parse_extra, serialize_extra, FileType, GitPackageDetails, InstallMode, Key, OperationExtra,
    Package, PackageBinary, PackageDesktopEntry, PackageExtra, PackageFile, PackageStatus,
    PackageWithDetails, Repository, RepositoryExtra, RepositoryKey, SourceType, TarPackageDetails,
    UrlPackageDetails,
};

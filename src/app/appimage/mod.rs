//! AppImage installation and lifecycle support.

pub mod install;
pub mod remove;
pub mod types;
pub mod update;
pub mod undo;
pub mod output;

// Re-export types
pub use types::{
    AppImageHandler, AppImageInstallResult, AppImageMetadata, AppImageUpdateInfo, AppInfo,
    AppImagePaths,
};

// Re-export install functions
pub use types::infer_package_name;

// Re-export undo handler
pub use undo::AppImageUndoHandler;

// Re-export output types
pub use output::{AppImageOutput, AppImageSummary};

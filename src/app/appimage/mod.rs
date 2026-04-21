//! AppImage installation and lifecycle support.

pub mod install;
pub mod output;
pub mod remove;
pub mod types;
pub mod undo;
pub mod update;

// Re-export types
pub use types::{
    AppImageHandler, AppImageInstallResult, AppImageMetadata, AppImagePaths, AppImageUpdateInfo,
    AppInfo,
};

// Re-export install functions
pub use types::infer_package_name;

// Re-export undo handler
pub use undo::AppImageUndoHandler;

// Re-export output types
pub use output::{AppImageOutput, AppImageSummary};

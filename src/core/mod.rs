pub mod cache;
pub mod dal;
pub mod error_ext;
pub mod errors;
pub mod events;
pub mod history;
pub mod models;
pub mod repository_service;
pub mod schema;
pub mod snapshot_manager;
pub mod source;
pub mod tar_manifest;
pub mod transaction;
pub mod transaction_manager;

// Re-export extension traits for ergonomic use
pub use error_ext::{CmdResultExt, DbResultExt, IoResultExt};

// Re-export types from source module
pub use source::{validate_slot_name, PackageSource, SlotInfo};

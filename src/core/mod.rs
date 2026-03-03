pub mod dal;
pub mod error_ext;
pub mod errors;
pub mod events;
pub mod history;
pub mod models;
pub mod repository_service;
pub mod schema;
pub mod snapshot_manager;
pub mod transaction;
pub mod transaction_manager;

// Re-export extension traits for ergonomic use
pub use error_ext::{CmdResultExt, DbResultExt, IoResultExt};

//! Data Access Layer for repositories and keys
//!
//! This module provides high-level abstractions for managing repositories
//! and GPG keys with proper referential integrity.

// Submodules
pub mod key;
pub mod models;
pub mod repository;
pub mod sync;
pub mod utils;

// Re-export models
pub use models::{Key, Repository, RepositoryKey};

// Re-export managers
pub use key::KeyManager;
pub use repository::RepositoryManager;

// Re-export sync
pub use sync::ConfigSync;

// Re-export utilities
pub use utils::{parse_datetime, parse_optional_datetime};

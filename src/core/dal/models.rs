//! Data models for the Data Access Layer
//!
//! This module contains the core data structures used by the DAL.

use chrono::{DateTime, Utc};

/// Repository information
#[derive(Debug, Clone)]
pub struct Repository {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub repo_type: String,
    pub enabled: bool,
    pub priority: i32,
    pub gpg_key_id: Option<i64>,
    pub added_at: DateTime<Utc>,
    pub last_refreshed_at: Option<DateTime<Utc>>,
    pub last_refresh_status: Option<String>,
    pub metadata: Option<String>,
    pub config_path: Option<String>,
    pub last_synced_at: Option<DateTime<Utc>>,
    pub sync_status: String,
}

/// GPG key information
#[derive(Debug, Clone)]
pub struct Key {
    pub id: i64,
    pub fingerprint: String,
    pub key_id: String,
    pub name: String,
    pub email: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub key_data: String,
    pub trust_level: i32,
    pub imported_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

/// Repository-Key association
#[derive(Debug, Clone)]
pub struct RepositoryKey {
    pub repository_id: i64,
    pub key_id: i64,
    pub priority: i32,
    pub added_at: DateTime<Utc>,
}

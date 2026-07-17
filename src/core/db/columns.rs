//! Centralized SELECT column lists for domain tables.
//!
//! Every DAL / history query that maps rows should use these constants so a
//! column addition is a single edit.

/// Canonical SELECT list for `packages`.
pub const PACKAGE_COLUMNS: &str = "id, name, version, source_type, source_name, \
    repository_id, install_mode, slot, install_path, launcher_path, \
    installed_at, updated_at, last_checked_at, latest_available, \
    is_default, is_self, status, arch, license, signed_by, extra";

/// Canonical SELECT list for `repositories`.
pub const REPOSITORY_COLUMNS: &str = "id, name, url, repo_type, enabled, priority, \
    gpg_key_id, added_at, last_refreshed_at, last_refresh_status, \
    config_path, last_synced_at, sync_status, distro, suite, allow_unsigned, extra";

/// Canonical SELECT list for `operations` (history).
pub const OPERATION_COLUMNS: &str = "id, action, package, source_type, source_name, \
    slot, version, details, timestamp, success, output, undone, undone_at, \
    undone_by_id, command, extra";

/// Canonical SELECT list for `keys`.
pub const KEY_COLUMNS: &str = "id, fingerprint, key_id, name, email, created_at, \
    expires_at, revoked_at, key_data, trust_level, imported_at, last_used_at, extra";

/// Canonical SELECT list for `transactions`.
pub const TRANSACTION_COLUMNS: &str =
    "id, status, started_at, completed_at, error_message, snapshot_id, extra";

/// Canonical SELECT list for `transaction_items`.
pub const TRANSACTION_ITEM_COLUMNS: &str = "id, transaction_id, package_id, action, \
    package_name, source_type, source_name, slot, repository_id, \
    old_version, new_version, success, error_message, extra";

/// Canonical SELECT list for `system_snapshots`.
pub const SNAPSHOT_COLUMNS: &str = "id, name, description, snapshot_type, created_at, \
    package_state, file_backup_path, storage_size, is_automatic, parent_snapshot_id, extra";

/// Canonical SELECT list for `package_files`.
pub const PACKAGE_FILE_COLUMNS: &str = "id, package_id, file_path, file_type, checksum, \
    checksum_type, permissions, size, created_at, extra";

/// Canonical SELECT list for `package_binaries`.
pub const PACKAGE_BINARY_COLUMNS: &str =
    "id, package_id, binary_name, target_path, symlink_path, is_primary, extra";

/// Canonical SELECT list for `package_desktop_entries`.
pub const PACKAGE_DESKTOP_ENTRY_COLUMNS: &str = "id, package_id, name, desktop_entry_path, extra";

/// Canonical SELECT list for `git_package_details`.
pub const GIT_PACKAGE_DETAILS_COLUMNS: &str = "package_id, repository_url, repository_owner, \
    repository_name, branch, tag, commit_hash, asset_name, asset_format, checksum, \
    checksum_type, extra";

/// Canonical SELECT list for `tar_package_details`.
pub const TAR_PACKAGE_DETAILS_COLUMNS: &str = "package_id, source_url, archive_path, \
    archive_format, checksum, checksum_type, extracted_root, extra";

/// Canonical SELECT list for `url_package_details`.
pub const URL_PACKAGE_DETAILS_COLUMNS: &str = "package_id, original_url, final_url, \
    cached_file_path, content_type, checksum, checksum_type, download_etag, \
    download_last_modified, extra";

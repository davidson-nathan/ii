use crate::core::time::Timestamp;
use rusqlite::{types::Type, types::Value as SqlValue, Connection, Row};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::str::FromStr;

use crate::core::errors::IiError;
use crate::core::source::PackageSource;
use crate::core::DbResultExt;

const DEFAULT_SLOT: &str = "default";
use crate::core::db::columns::OPERATION_COLUMNS;

/// Normalize `packages.source_type` / `source_name` for write.
///
/// Accepts CLI short prefixes (`rpm`, `deb`, `zst`, `sys`, `app`, `fpk`) and
/// maps them to the canonical long forms required by the packages table
/// (and by legacy DBs that still have a `source_type` CHECK). Empty
/// `source_name` is filled from the resolved type; non-empty names are kept.
///
/// Returns: (canonical source_type, resolved source_name)
pub fn normalize_source_values(source_type: &str, source_name: &str) -> (String, String) {
    let norm_type = canonicalize_package_source_type(source_type);

    let norm_name: String = if source_name.is_empty() {
        norm_type.clone()
    } else {
        source_name.to_string()
    };

    (norm_type, norm_name)
}

/// Map short CLI / operations source tags to packages-table source_type values.
fn canonicalize_package_source_type(source_type: &str) -> String {
    match source_type.to_ascii_lowercase().as_str() {
        "sys" | "native" => "native".to_string(),
        "deb" | "cross-deb" => "cross-deb".to_string(),
        "rpm" | "cross-rpm" => "cross-rpm".to_string(),
        "zst" | "cross-zst" => "cross-zst".to_string(),
        "app" | "appimage" => "appimage".to_string(),
        "fpk" | "flatpak" => "flatpak".to_string(),
        "github" | "git-github" => "git-github".to_string(),
        "gitlab" | "git-gitlab" => "git-gitlab".to_string(),
        "git" => "git".to_string(),
        "tar" | "tarball" => "tar".to_string(),
        "url" => "url".to_string(),
        "local" => "local".to_string(),
        "manual" => "manual".to_string(),
        other => other.to_string(),
    }
}

/// Resolve `packages.install_path` for inserts when the caller has no single root.
///
/// Prefer a non-empty caller path. Otherwise use `/usr` for system-wide installs
/// (matches native tracker) and `~/.local` for user installs.
fn default_install_path(install_mode: &str, install_dir: Option<&str>) -> String {
    if let Some(path) = install_dir.map(str::trim).filter(|p| !p.is_empty()) {
        return path.to_string();
    }
    match install_mode {
        "user" => "~/.local".to_string(),
        _ => "/usr".to_string(),
    }
}

/// Action types for history tracking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Install,
    Remove,
    InstallSys,
    InstallCross,
    InstallGit,
    InstallAppImage,
    InstallFlatpak,
    Update,
    Purge,
    /// Value written by a newer ii; preserved for forward compatibility
    Unknown(String),
}

impl Action {
    /// Convert action to a string representation for database storage.
    pub fn as_str(&self) -> &str {
        match self {
            Action::Install => "install",
            Action::Remove => "remove",
            Action::InstallSys => "install-sys",
            Action::InstallCross => "install-cross",
            Action::InstallGit => "install-git",
            Action::InstallAppImage => "install-appimage",
            Action::InstallFlatpak => "install-flatpak",
            Action::Update => "update",
            Action::Purge => "purge",
            Action::Unknown(s) => s.as_str(),
        }
    }

    /// Check if this action type can be undone.
    ///
    /// Update operations are validated against their retained artifact or
    /// package-manager downgrade metadata when undo executes.
    pub fn is_undoable(&self) -> bool {
        matches!(
            self,
            Action::Install
                | Action::Remove
                | Action::InstallSys
                | Action::InstallCross
                | Action::InstallGit
                | Action::InstallAppImage
                | Action::InstallFlatpak
                | Action::Update
                | Action::Purge
        )
    }

    /// Get the reverse action for undo planning.
    ///
    /// Update is its own inverse because undo and redo select opposite versions.
    pub fn reverse(&self) -> Result<Self, IiError> {
        match self {
            Action::Install
            | Action::InstallSys
            | Action::InstallCross
            | Action::InstallGit
            | Action::InstallAppImage
            | Action::InstallFlatpak => Ok(Action::Remove),
            Action::Remove | Action::Purge => Ok(Action::Install),
            Action::Update => Ok(Action::Update),
            Action::Unknown(s) => Err(IiError::InvalidOperation(format!(
                "Unknown action '{}' cannot be undone",
                s
            ))),
        }
    }
}

impl FromStr for Action {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        use crate::core::db::enum_registry;
        match enum_registry::canonicalize(&enum_registry::ACTION, s) {
            Some("install") => Ok(Action::Install),
            Some("remove") => Ok(Action::Remove),
            Some("install-sys") => Ok(Action::InstallSys),
            Some("install-cross") => Ok(Action::InstallCross),
            Some("install-git") => Ok(Action::InstallGit),
            Some("install-appimage") => Ok(Action::InstallAppImage),
            Some("install-flatpak") => Ok(Action::InstallFlatpak),
            Some("update") => Ok(Action::Update),
            Some("purge") => Ok(Action::Purge),
            Some(other) => Ok(Action::Unknown(other.to_string())),
            None => Ok(Action::Unknown(s.to_string())),
        }
    }
}

impl std::fmt::Display for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Source-specific operation details persisted as JSON.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum OperationDetails {
    Native(NativeDetails),
    CrossDeb(CrossDebDetails),
    CrossRpm(CrossRpmDetails),
    CrossZst(CrossZstDetails),
    Tar(TarDetails),
    Git(GitDetails),
    AppImage(AppImageDetails),
    Flatpak(FlatpakDetails),
    Update(UpdateDetails),
    Language(crate::app::language::store::LanguageRecord),
    LanguageTool {
        executable: String,
        arguments: Vec<String>,
    },
    LanguageComponent {
        before: crate::app::language::store::LanguageRecord,
        after: crate::app::language::store::LanguageRecord,
    },
    LanguageSwitch {
        before: crate::app::language::store::LanguageRecord,
        after: crate::app::language::store::LanguageRecord,
    },
}

/// Version and replay metadata captured for an update operation.
///
/// Undo and redo re-run the package source install path for the target
/// version, so the recorded metadata only needs enough state to fetch that
/// exact version again: an artifact URL for appimage/cross updates and the
/// Flatpak commit hashes captured around the update.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateDetails {
    pub from_version: String,
    pub to_version: String,
    /// Exact artifact URL that served `to_version` (appimage/cross).
    #[serde(default)]
    pub artifact_url: Option<String>,
    /// Flatpak commit that serves `to_version` after the update.
    #[serde(default)]
    pub flatpak_commit: Option<String>,
    /// Flatpak commit that served `from_version` before the update.
    #[serde(default)]
    pub flatpak_from_commit: Option<String>,
    #[serde(default)]
    pub package_manager: Option<String>,
}

impl OperationDetails {
    pub fn native(repository: impl Into<String>) -> Self {
        Self::Native(NativeDetails {
            repository: repository.into(),
        })
    }

    pub fn cross_deb(
        url: impl Into<String>,
        install_dir: Option<String>,
        launcher_path: Option<String>,
        desktop_entry_path: Option<String>,
        file_manifest: Vec<String>,
    ) -> Self {
        Self::CrossDeb(CrossDebDetails {
            url: url.into(),
            install_dir,
            launcher_path,
            desktop_entry_path,
            file_manifest,
        })
    }

    pub fn cross_rpm(
        url: impl Into<String>,
        install_dir: Option<String>,
        launcher_path: Option<String>,
        desktop_entry_path: Option<String>,
        file_manifest: Vec<String>,
    ) -> Self {
        Self::CrossRpm(CrossRpmDetails {
            url: url.into(),
            install_dir,
            launcher_path,
            desktop_entry_path,
            file_manifest,
        })
    }

    pub fn cross_zst(
        url: impl Into<String>,
        install_dir: Option<String>,
        launcher_path: Option<String>,
        desktop_entry_path: Option<String>,
        file_manifest: Vec<String>,
    ) -> Self {
        Self::CrossZst(CrossZstDetails {
            url: url.into(),
            install_dir,
            launcher_path,
            desktop_entry_path,
            file_manifest,
        })
    }

    pub fn tar(
        url: impl Into<String>,
        install_dir: Option<String>,
        launcher_path: Option<String>,
        desktop_entry_path: Option<String>,
        extracted_files: Vec<String>,
    ) -> Self {
        Self::Tar(TarDetails {
            url: url.into(),
            install_dir,
            launcher_path,
            desktop_entry_path,
            extracted_files,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn git(
        url: impl Into<String>,
        format: Option<String>,
        arch: Option<String>,
        libc: Option<String>,
        slot: Option<String>,
        binary_name: Option<String>,
        launcher_path: Option<String>,
        desktop_entry_path: Option<String>,
        asset_name: Option<String>,
    ) -> Self {
        Self::Git(GitDetails {
            url: url.into(),
            format,
            arch,
            libc,
            slot,
            binary_name,
            launcher_path,
            desktop_entry_path,
            asset_name,
        })
    }

    pub fn appimage(
        url: impl Into<String>,
        asset_url: Option<String>,
        binary_path: Option<String>,
        launcher_path: Option<String>,
        desktop_entry_path: Option<String>,
    ) -> Self {
        Self::AppImage(AppImageDetails {
            url: url.into(),
            asset_url,
            binary_path,
            launcher_path,
            desktop_entry_path,
        })
    }

    pub fn flatpak(remote: impl Into<String>, branch: impl Into<String>) -> Self {
        Self::Flatpak(FlatpakDetails {
            remote: remote.into(),
            branch: branch.into(),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NativeDetails {
    pub repository: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CrossDebDetails {
    pub url: String,
    pub install_dir: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
    pub file_manifest: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CrossRpmDetails {
    pub url: String,
    pub install_dir: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
    pub file_manifest: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CrossZstDetails {
    pub url: String,
    pub install_dir: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
    pub file_manifest: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TarDetails {
    pub url: String,
    pub install_dir: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
    pub extracted_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GitDetails {
    pub url: String,
    pub format: Option<String>,
    pub arch: Option<String>,
    pub libc: Option<String>,
    pub slot: Option<String>,
    pub binary_name: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
    #[serde(default)]
    pub asset_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppImageDetails {
    pub url: String,
    /// Resolved (redirect-followed) download URL when it pins the installed
    /// version. None when the source URL is a rolling link that no longer
    /// serves the installed version, which makes the op non-replayable.
    #[serde(default)]
    pub asset_url: Option<String>,
    pub binary_path: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FlatpakDetails {
    pub remote: String,
    pub branch: String,
}

/// Metadata associated with a history operation.
#[derive(Debug, Clone, PartialEq)]
pub struct OperationMeta {
    pub source: PackageSource,
    pub slot: String,
    pub version: Option<String>,
    pub details: Option<OperationDetails>,
    pub output: Option<String>,
    pub command: Option<String>,
}

impl Default for OperationMeta {
    fn default() -> Self {
        Self {
            source: PackageSource::Native,
            slot: DEFAULT_SLOT.to_string(),
            version: None,
            details: None,
            output: None,
            command: None,
        }
    }
}

/// Builder for operation metadata.
#[derive(Debug, Clone)]
pub struct OperationMetaBuilder {
    meta: OperationMeta,
}

impl OperationMetaBuilder {
    pub fn new(source: PackageSource) -> Self {
        Self {
            meta: OperationMeta {
                source,
                ..OperationMeta::default()
            },
        }
    }

    pub fn slot(mut self, slot: impl Into<String>) -> Self {
        self.meta.slot = slot.into();
        self
    }

    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.meta.version = Some(version.into());
        self
    }

    pub fn details(mut self, details: OperationDetails) -> Self {
        self.meta.details = Some(details);
        self
    }

    pub fn output(mut self, output: impl Into<String>) -> Self {
        self.meta.output = Some(output.into());
        self
    }

    pub fn command(mut self, command: impl Into<String>) -> Self {
        self.meta.command = Some(command.into());
        self
    }

    pub fn build(self) -> OperationMeta {
        self.meta
    }
}

/// History entry structure.
#[derive(Debug, Clone)]
pub struct Operation {
    pub id: i64,
    pub action: Action,
    pub package: String,
    pub source: PackageSource,
    pub slot: String,
    pub version: Option<String>,
    pub details: Option<OperationDetails>,
    pub timestamp: Timestamp,
    pub success: bool,
    pub output: Option<String>,
    pub undone: bool,
    pub undone_at: Option<Timestamp>,
    pub undone_by_id: Option<i64>,
    pub command: Option<String>,
}

/// Package information from installed_packages table.
#[derive(Debug, Clone)]
pub struct PackageInfo {
    pub id: i64,
    pub name: String,
    pub version: String,
    pub repo_name: String,
    pub install_mode: String,
    pub install_date: String,
    pub last_checked: Option<String>,
    pub latest_available: Option<String>,
    pub install_dir: Option<String>,
    pub launcher_path: Option<String>,
    pub desktop_entry_path: Option<String>,
    pub source: String,
    pub slot: String,
}

impl PackageInfo {
    /// Check if an update is available.
    pub fn has_update(&self) -> bool {
        match &self.latest_available {
            Some(latest) => latest != &self.version,
            None => false,
        }
    }
}

/// History manager for SQLite operations.
#[derive(Debug)]
pub struct History {
    pub db: Connection,
}

impl History {
    /// Create a new History instance.
    pub fn new(db_path: &Path) -> Result<Self, IiError> {
        let db = crate::core::db::open(db_path)?;
        Ok(Self { db })
    }

    /// Initialize the database schema for operations.
    pub fn init(&self) -> Result<(), IiError> {
        // Schema is now managed by SchemaManager::initialize()
        // This method is kept for backward compatibility but does nothing
        Ok(())
    }

    pub fn record_verification(
        &self,
        id: i64,
        evidence: &crate::infra::verification::Provenance,
    ) -> Result<(), IiError> {
        self.db
            .execute(
                "INSERT INTO operation_verifications
             (operation_id, verified_key_fingerprint, expected_checksum, computed_checksum)
             VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![
                    id,
                    evidence.verified_key_fingerprint,
                    evidence.expected_checksum,
                    evidence.computed_checksum
                ],
            )
            .to_db_result()?;
        Ok(())
    }

    pub fn verification(
        &self,
        id: i64,
    ) -> Result<Option<crate::infra::verification::Provenance>, IiError> {
        use rusqlite::OptionalExtension;
        self.db.query_row(
            "SELECT verified_key_fingerprint, expected_checksum, computed_checksum FROM operation_verifications WHERE operation_id = ?1",
            [id],
            |row| Ok(crate::infra::verification::Provenance {
                verified_key_fingerprint: row.get(0)?,
                expected_checksum: row.get(1)?,
                computed_checksum: row.get(2)?,
            }),
        ).optional().to_db_result()
    }

    /// Record an operation with default native metadata.
    pub fn record(
        &self,
        action: Action,
        package: &str,
        success: bool,
        output: Option<&str>,
    ) -> Result<i64, IiError> {
        let mut builder = OperationMetaBuilder::new(PackageSource::Native).slot(DEFAULT_SLOT);
        if let Some(msg) = output {
            builder = builder.output(msg.to_string());
        }

        self.record_with_meta(action, package, success, builder.build())
    }

    /// Record an operation with explicit metadata.
    pub fn record_with_meta(
        &self,
        action: Action,
        package: &str,
        success: bool,
        meta: OperationMeta,
    ) -> Result<i64, IiError> {
        let timestamp = Timestamp::now().to_rfc3339();
        let details_json = match meta.details {
            Some(details) => Some(serde_json::to_string(&details)?),
            None => None,
        };

        // Capture the command if not already set in meta
        let command = meta
            .command
            .unwrap_or_else(|| std::env::args().collect::<Vec<_>>().join(" "));

        self.db
            .execute(
                "INSERT INTO operations (action, package, source_type, source_name, slot, version, details, timestamp, success, output, undone, undone_at, undone_by_id, command)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, NULL, NULL, ?)",
                rusqlite::params![
                    action.as_str(),
                    package,
                    source_to_db(&meta.source),
                    if meta.source == PackageSource::Language { package } else { source_to_db(&meta.source) },
                    if meta.slot.is_empty() { DEFAULT_SLOT } else { meta.slot.as_str() },
                    meta.version,
                    details_json,
                    timestamp,
                    if success { 1 } else { 0 },
                    meta.output,
                    command,
                ],
            )
            .to_db_result()?;

        Ok(self.db.last_insert_rowid())
    }

    /// Record an install operation for native packages.
    pub fn record_install(&self, package: &str) -> Result<i64, IiError> {
        self.record(Action::Install, package, true, None)
    }

    pub fn record_install_native(
        &self,
        package: &str,
        version: Option<&str>,
        repository: Option<&str>,
    ) -> Result<i64, IiError> {
        let mut builder = OperationMetaBuilder::new(PackageSource::Native).slot(DEFAULT_SLOT);
        if let Some(v) = version {
            builder = builder.version(v.to_string());
        }
        if let Some(repo) = repository {
            builder = builder.details(OperationDetails::native(repo.to_string()));
        }

        self.record_with_meta(Action::Install, package, true, builder.build())
    }

    pub fn record_install_cross(
        &self,
        action: Action,
        package: &str,
        source: PackageSource,
        slot: Option<&str>,
        version: Option<&str>,
        details: Option<OperationDetails>,
    ) -> Result<i64, IiError> {
        let mut builder = OperationMetaBuilder::new(source).slot(slot.unwrap_or(DEFAULT_SLOT));
        if let Some(v) = version {
            builder = builder.version(v.to_string());
        }
        if let Some(d) = details {
            builder = builder.details(d);
        }

        self.record_with_meta(action, package, true, builder.build())
    }

    pub fn record_install_git(
        &self,
        package: &str,
        slot: Option<&str>,
        version: Option<&str>,
        details: Option<OperationDetails>,
    ) -> Result<i64, IiError> {
        self.record_install_cross(
            Action::InstallGit,
            package,
            PackageSource::GitHub,
            slot,
            version,
            details,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_git_package_metadata(
        &self,
        name: &str,
        source_type: &str,
        repository_url: &str,
        version: &str,
        commit_hash: Option<&str>,
        install_path: &str,
        binary_path: &str,
        desktop_entry_path: Option<&str>,
        checksum: Option<&str>,
        is_self: bool,
        asset_name: Option<&str>,
        asset_format: Option<&str>,
        slot: &str,
    ) -> Result<(), IiError> {
        use crate::core::dal::{
            GitPackageDetailsRepository, PackageBinaryRepository, PackageDesktopEntryRepository,
            PackageRepository,
        };
        use crate::core::models::{
            GitPackageDetails, Package, PackageBinary, PackageDesktopEntry, SourceType,
        };

        let normalized_slot = if slot.trim().is_empty() {
            DEFAULT_SLOT
        } else {
            slot
        };

        // Callers pass canonical source_type (git-github / git-gitlab)
        let source_type_str = match source_type {
            "git-github" | "git-gitlab" => source_type,
            other => other,
        };

        let source_type_enum = match source_type_str {
            "git-github" => SourceType::Github,
            "git-gitlab" => SourceType::Gitlab,
            _ => SourceType::Manual,
        };

        // Create/update package
        let mut package = Package::new(
            name.to_string(),
            version.to_string(),
            source_type_enum,
            source_type_str.to_string(), // source_name is the normalized source_type string
            install_path.to_string(),
        );
        package.slot = normalized_slot.to_string();
        package.launcher_path = if !binary_path.is_empty() {
            Some(binary_path.to_string())
        } else {
            None
        };
        package.is_self = is_self;

        let pkg_id = PackageRepository::new(&self.db).upsert(&package)?;

        // Create/update git details
        let mut details = GitPackageDetails::new(pkg_id, repository_url.to_string());
        details.repository_url = repository_url.to_string();
        if let Some(owner) = self.extract_github_owner(repository_url) {
            details.repository_owner = Some(owner);
        }
        details.repository_name = Some(name.to_string());
        details.commit_hash = commit_hash.map(|s| s.to_string());
        details.asset_name = asset_name.map(|s| s.to_string());
        details.asset_format = asset_format.map(|s| s.to_string());
        details.checksum = checksum.map(|s| s.to_string());

        GitPackageDetailsRepository::new(&self.db).upsert(&details)?;

        // Update binaries - delete old ones and insert new
        if !binary_path.is_empty() {
            PackageBinaryRepository::new(&self.db).delete_by_package_id(pkg_id)?;
            let binary_name = binary_path.rsplit('/').next().unwrap_or("binary");
            let binary = PackageBinary::new(
                pkg_id,
                binary_name.to_string(),
                binary_path.to_string(),
                binary_path.to_string(), // symlink_path same as target for now
            );
            let binary_repo = PackageBinaryRepository::new(&self.db);
            let binary_id = binary_repo.insert(&binary)?;
            binary_repo.set_primary(pkg_id, binary_id)?;
        }

        // Update desktop entries
        if let Some(de_path) = desktop_entry_path {
            PackageDesktopEntryRepository::new(&self.db).delete_by_package_id(pkg_id)?;
            let entry = PackageDesktopEntry::new(pkg_id, name.to_string(), de_path.to_string());
            PackageDesktopEntryRepository::new(&self.db).insert(&entry)?;
        }

        Ok(())
    }

    /// Extract GitHub owner from repository URL
    fn extract_github_owner(&self, url: &str) -> Option<String> {
        // Parse owner from "https://github.com/owner/repo"
        let parts: Vec<&str> = url.rsplit('/').collect();
        if parts.len() >= 2 {
            parts.get(1).map(|s| s.to_string())
        } else {
            None
        }
    }

    pub fn record_install_appimage(
        &self,
        package: &str,
        slot: Option<&str>,
        version: Option<&str>,
        details: Option<OperationDetails>,
    ) -> Result<i64, IiError> {
        self.record_install_cross(
            Action::InstallAppImage,
            package,
            PackageSource::AppImage,
            slot,
            version,
            details,
        )
    }

    pub fn record_install_flatpak(
        &self,
        package: &str,
        version: Option<&str>,
        details: Option<OperationDetails>,
    ) -> Result<i64, IiError> {
        self.record_install_cross(
            Action::InstallFlatpak,
            package,
            PackageSource::Flatpak,
            Some(DEFAULT_SLOT),
            version,
            details,
        )
    }

    /// Record a remove operation with default native metadata.
    pub fn record_remove(&self, package: &str) -> Result<i64, IiError> {
        self.record(Action::Remove, package, true, None)
    }

    pub fn record_remove_with_context(
        &self,
        package: &str,
        source: PackageSource,
        slot: Option<&str>,
        version: Option<&str>,
        details: Option<OperationDetails>,
    ) -> Result<i64, IiError> {
        let mut builder = OperationMetaBuilder::new(source).slot(slot.unwrap_or(DEFAULT_SLOT));
        if let Some(v) = version {
            builder = builder.version(v.to_string());
        }
        if let Some(d) = details {
            builder = builder.details(d);
        }

        self.record_with_meta(Action::Remove, package, true, builder.build())
    }

    pub fn record_purge(&self, package: &str) -> Result<i64, IiError> {
        self.record(Action::Purge, package, true, None)
    }

    pub fn record_update(&self, package: &str, output: Option<&str>) -> Result<i64, IiError> {
        self.record(Action::Update, package, true, output)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_update_with_context(
        &self,
        package: &str,
        source: PackageSource,
        slot: &str,
        from_version: &str,
        to_version: &str,
        artifact_url: Option<String>,
        flatpak_commit: Option<String>,
        flatpak_from_commit: Option<String>,
        package_manager: Option<String>,
    ) -> Result<i64, IiError> {
        let details = OperationDetails::Update(UpdateDetails {
            from_version: from_version.to_string(),
            to_version: to_version.to_string(),
            artifact_url,
            flatpak_commit,
            flatpak_from_commit,
            package_manager,
        });
        let meta = OperationMetaBuilder::new(source)
            .slot(slot)
            .version(to_version)
            .details(details)
            .output(format!("{} -> {}", from_version, to_version))
            .build();
        self.record_with_meta(Action::Update, package, true, meta)
    }

    /// Record remove operation by discovering package context from packages.
    pub fn record_remove_for_installed(
        &self,
        package: &str,
        slot: Option<&str>,
    ) -> Result<i64, IiError> {
        let slot_name = slot.unwrap_or(DEFAULT_SLOT);

        let context = self
            .db
            .query_row(
                "SELECT source_type, slot, version FROM packages WHERE name = ? AND slot = ? AND status = 'installed' LIMIT 1",
                rusqlite::params![package, slot_name],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            );

        match context {
            Ok((source_str, slot_value, version)) => {
                let source = source_str.parse::<PackageSource>().map_err(|e| {
                    IiError::InvalidOperation(format!(
                        "Invalid package source '{}': {}",
                        source_str, e
                    ))
                })?;
                let details = self.latest_install_details(package, &slot_value)?;
                self.record_remove_with_context(
                    package,
                    source,
                    Some(&slot_value),
                    version.as_deref(),
                    details,
                )
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => self.record_remove(package),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// List operations with optional limit.
    pub fn list(&self, limit: Option<usize>) -> Result<Vec<Operation>, IiError> {
        let limit = limit.unwrap_or(50) as i64;

        let mut stmt = self
            .db
            .prepare(&format!(
                "SELECT {} FROM operations ORDER BY id DESC LIMIT ?",
                OPERATION_COLUMNS
            ))
            .to_db_result()?;

        let rows = stmt
            .query_map([limit], parse_operation_row)
            .to_db_result()?;

        let mut operations = Vec::new();
        for op in rows {
            operations.push(op.to_db_result()?);
        }

        Ok(operations)
    }

    /// List operations with optional filters.
    pub fn list_filtered(
        &self,
        limit: Option<usize>,
        package: Option<&str>,
        action: Option<Action>,
        source: Option<PackageSource>,
    ) -> Result<Vec<Operation>, IiError> {
        let mut query = format!("SELECT {} FROM operations", OPERATION_COLUMNS);
        let mut where_clauses = Vec::new();
        let mut params = Vec::new();

        if let Some(pkg) = package {
            where_clauses.push("package = ?".to_string());
            params.push(SqlValue::Text(pkg.to_string()));
        }

        if let Some(action_value) = action {
            where_clauses.push("action = ?".to_string());
            params.push(SqlValue::Text(action_value.as_str().to_string()));
        }

        if let Some(source_value) = source {
            where_clauses.push("source_type = ?".to_string());
            params.push(SqlValue::Text(source_to_db(&source_value).to_string()));
        }

        if !where_clauses.is_empty() {
            query.push_str(" WHERE ");
            query.push_str(&where_clauses.join(" AND "));
        }

        query.push_str(" ORDER BY id DESC LIMIT ?");
        params.push(SqlValue::Integer(limit.unwrap_or(50) as i64));

        let mut stmt = self.db.prepare(&query).to_db_result()?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(params), parse_operation_row)
            .to_db_result()?;

        let mut operations = Vec::new();
        for op in rows {
            operations.push(op.to_db_result()?);
        }

        Ok(operations)
    }

    /// Get a specific operation by ID.
    pub fn get(&self, id: i64) -> Result<Operation, IiError> {
        let mut stmt = self
            .db
            .prepare(&format!(
                "SELECT {} FROM operations WHERE id = ?",
                OPERATION_COLUMNS
            ))
            .to_db_result()?;

        stmt.query_row([id], parse_operation_row)
            .map_err(IiError::DatabaseError)
    }

    /// Get operations for a specific package.
    pub fn get_package_history(&self, package: &str) -> Result<Vec<Operation>, IiError> {
        let mut stmt = self
            .db
            .prepare(&format!(
                "SELECT {} FROM operations WHERE package = ? ORDER BY id DESC",
                OPERATION_COLUMNS
            ))
            .to_db_result()?;

        let rows = stmt
            .query_map([package], parse_operation_row)
            .to_db_result()?;

        let mut operations = Vec::new();
        for op in rows {
            operations.push(op.to_db_result()?);
        }

        Ok(operations)
    }

    /// Get count of operations.
    pub fn count(&self) -> Result<i64, IiError> {
        self.db
            .query_row("SELECT COUNT(*) FROM operations", [], |row| row.get(0))
            .map_err(IiError::DatabaseError)
    }

    /// Clear all operations.
    pub fn clear(&self) -> Result<(), IiError> {
        self.db
            .execute("DELETE FROM operations", [])
            .to_db_result()?;
        Ok(())
    }

    /// Get the last undoable operation.
    ///
    /// Updates are default-undoable except a native multi-package system
    /// upgrade (no single-version replay) and legacy native updates that
    /// predate package-manager metadata.
    pub fn get_last_undoable(&self) -> Result<Option<Operation>, IiError> {
        let undoable_actions = [
            "install",
            "install-sys",
            "install-cross",
            "install-git",
            "install-appimage",
            "install-flatpak",
            "remove",
            "purge",
            "update",
        ];

        let placeholders = ["?"; 9];
        let placeholders_str = placeholders.join(",");

        let mut stmt = self
            .db
            .prepare(&format!(
                "SELECT {} FROM operations WHERE success = 1 AND undone = 0 AND action IN ({}) ORDER BY id DESC",
                OPERATION_COLUMNS, placeholders_str
            ))
            .to_db_result()?;

        let rows = stmt
            .query_map(undoable_actions, parse_operation_row)
            .to_db_result()?;
        for row in rows {
            let operation = row.to_db_result()?;
            if Self::default_undoable(&operation) {
                return Ok(Some(operation));
            }
        }
        Ok(None)
    }

    /// True when an operation is a good default undo target.
    ///
    /// Updates are replayed by re-running the source install path, so any
    /// update is default-undoable except a native multi-package system
    /// upgrade (no single-version replay) and legacy native updates that
    /// predate package-manager metadata.
    fn default_undoable(operation: &Operation) -> bool {
        if operation.action != Action::Update {
            return true;
        }
        if operation.source == PackageSource::Native && operation.package == "system-upgrade" {
            return false;
        }
        if operation.source == PackageSource::Native {
            return matches!(
                operation.details,
                Some(OperationDetails::Update(UpdateDetails {
                    package_manager: Some(_),
                    ..
                }))
            );
        }
        true
    }

    /// Get the last operation currently in undone state.
    pub fn get_last_undone(&self) -> Result<Option<Operation>, IiError> {
        let mut stmt = self
            .db
            .prepare(&format!(
                "SELECT {} FROM operations WHERE success = 1 AND undone = 1 ORDER BY id DESC LIMIT 1",
                OPERATION_COLUMNS
            ))
            .to_db_result()?;

        match stmt.query_row([], parse_operation_row) {
            Ok(op) => Ok(Some(op)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Resolve and validate an operation for undo.
    pub fn get_undo_operation(&self, id: Option<i64>) -> Result<Operation, IiError> {
        let operation = match id {
            Some(operation_id) => self.get(operation_id)?,
            None => self.get_last_undoable()?.ok_or_else(|| {
                IiError::InvalidOperation("No operation available to undo".to_string())
            })?,
        };

        if !operation.success {
            return Err(IiError::InvalidOperation(format!(
                "Operation {} failed and cannot be undone",
                operation.id
            )));
        }

        if operation.undone {
            return Err(IiError::InvalidOperation(format!(
                "Operation {} is already undone",
                operation.id
            )));
        }

        // Check if this action type can be undone
        if !operation.action.is_undoable() {
            return Err(IiError::InvalidOperation(format!(
                "Operation {} ({}) cannot be undone because its action is unsupported.",
                operation.id, operation.action
            )));
        }

        Ok(operation)
    }

    /// Resolve and validate an operation for redo.
    pub fn get_redo_operation(&self, id: Option<i64>) -> Result<Operation, IiError> {
        let operation = match id {
            Some(operation_id) => self.get(operation_id)?,
            None => self.get_last_undone()?.ok_or_else(|| {
                IiError::InvalidOperation("No operation available to redo".to_string())
            })?,
        };

        if !operation.success {
            return Err(IiError::InvalidOperation(format!(
                "Operation {} failed and cannot be redone",
                operation.id
            )));
        }

        if !operation.undone {
            return Err(IiError::InvalidOperation(format!(
                "Operation {} was not undone and cannot be redone",
                operation.id
            )));
        }

        Ok(operation)
    }

    /// Mark an operation as undone.
    pub fn mark_undone(&self, id: i64, undone_by_id: i64) -> Result<(), IiError> {
        let now = Timestamp::now().to_rfc3339();
        self.db
            .execute(
                "UPDATE operations SET undone = 1, undone_at = ?, undone_by_id = ? WHERE id = ?",
                rusqlite::params![now, undone_by_id, id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Mark an operation as active again after redo.
    pub fn mark_redone(&self, id: i64) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE operations SET undone = 0, undone_at = NULL, undone_by_id = NULL WHERE id = ?",
                [id],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Record undo bookkeeping for a successfully executed undo.
    pub fn record_undo(&self, operation: &Operation) -> Result<i64, IiError> {
        let undo_action = operation.action.reverse()?;

        let mut builder =
            OperationMetaBuilder::new(operation.source.clone()).slot(operation.slot.clone());
        // An update undo records the actual transition (to -> from) instead
        // of copying the original details, so history stays linear.
        let (version, details) = match &operation.details {
            Some(OperationDetails::Update(update)) if undo_action == Action::Update => (
                Some(update.from_version.clone()),
                Some(OperationDetails::Update(UpdateDetails {
                    from_version: update.to_version.clone(),
                    to_version: update.from_version.clone(),
                    artifact_url: None,
                    flatpak_commit: update.flatpak_from_commit.clone(),
                    flatpak_from_commit: update.flatpak_commit.clone(),
                    package_manager: update.package_manager.clone(),
                })),
            ),
            _ => (operation.version.clone(), operation.details.clone()),
        };
        if let Some(version) = version {
            builder = builder.version(version);
        }
        if let Some(details) = details {
            builder = builder.details(details);
        }
        builder = builder.output(format!("undo of operation {}", operation.id));

        let undo_id =
            self.record_with_meta(undo_action, &operation.package, true, builder.build())?;
        self.mark_undone(operation.id, undo_id)?;
        Ok(undo_id)
    }

    /// Record redo bookkeeping for a successfully executed redo.
    pub fn record_redo(&self, operation: &Operation) -> Result<i64, IiError> {
        let mut builder =
            OperationMetaBuilder::new(operation.source.clone()).slot(operation.slot.clone());
        if let Some(version) = &operation.version {
            builder = builder.version(version.clone());
        }
        if let Some(details) = &operation.details {
            builder = builder.details(details.clone());
        }
        builder = builder.output(format!("redo of operation {}", operation.id));

        let redo_id = self.record_with_meta(
            operation.action.clone(),
            &operation.package,
            true,
            builder.build(),
        )?;
        self.mark_redone(operation.id)?;
        Ok(redo_id)
    }

    /// Backward-compatible undo helper.
    pub fn undo(&mut self, id: i64) -> Result<Operation, IiError> {
        let operation = self.get_undo_operation(Some(id))?;
        self.record_undo(&operation)?;
        Ok(operation)
    }

    /// Redo helper.
    pub fn redo(&mut self, id: Option<i64>) -> Result<Operation, IiError> {
        let operation = self.get_redo_operation(id)?;
        self.record_redo(&operation)?;
        Ok(operation)
    }

    pub(crate) fn latest_install_details(
        &self,
        package: &str,
        slot: &str,
    ) -> Result<Option<OperationDetails>, IiError> {
        let mut stmt = self
            .db
            .prepare(
                "SELECT details
                 FROM operations
                 WHERE package = ?
                   AND slot = ?
                   AND success = 1
                   AND action IN ('install', 'install-sys', 'install-cross', 'install-git', 'install-appimage', 'install-flatpak')
                 ORDER BY id DESC
                 LIMIT 1",
            )
            .to_db_result()?;

        let details_json = match stmt.query_row(rusqlite::params![package, slot], |row| {
            row.get::<_, Option<String>>(0)
        }) {
            Ok(value) => value,
            Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
            Err(e) => return Err(IiError::DatabaseError(e)),
        };

        match details_json {
            Some(raw) => Ok(Some(serde_json::from_str(&raw)?)),
            None => Ok(None),
        }
    }

    /// Record an installed package with repo_name FK.
    ///
    /// `install_dir` may be `None` for PM-installed packages (native/cross DEB/RPM)
    /// whose files land in multiple paths. In that case a mode-based default is
    /// stored so `packages.install_path` (NOT NULL) is always satisfied.
    #[allow(unused_variables)]
    #[allow(clippy::too_many_arguments)]
    pub fn record_package(
        &self,
        repo_name: &str,
        name: &str,
        version: &str,
        install_mode: &str,
        install_dir: Option<&str>,
        launcher_path: Option<&str>,
        desktop_entry_path: Option<&str>,
        source: &str,
        slot: &str,
    ) -> Result<i64, IiError> {
        use crate::core::dal::PackageDesktopEntryRepository;
        use crate::core::models::PackageDesktopEntry;

        // Normalize source_type and source_name to prevent duplicate entries
        let (norm_source_type, norm_source_name) = normalize_source_values(source, repo_name);

        // packages.install_path is NOT NULL. Cross/native PM installs often have no
        // single install root; use a stable default rather than failing the row.
        let install_path = default_install_path(install_mode, install_dir);

        let mut stmt = self.db.prepare(
        "INSERT INTO packages (name, version, source_name, install_mode, install_path, launcher_path, source_type, slot, status)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'installed')
        ON CONFLICT(name, source_type, source_name, slot) DO UPDATE SET
            version = excluded.version,
            install_mode = excluded.install_mode,
            install_path = excluded.install_path,
            launcher_path = excluded.launcher_path,
            updated_at = CURRENT_TIMESTAMP"
    ).to_db_result()?;

        stmt.execute(rusqlite::params![
            name,
            version,
            norm_source_name,
            install_mode,
            install_path,
            launcher_path,
            norm_source_type,
            slot,
        ])
        .to_db_result()?;

        // Resolve package id (ON CONFLICT update may not advance last_insert_rowid)
        let pkg_id: i64 = self
            .db
            .query_row(
                "SELECT id FROM packages WHERE name = ? AND source_type = ? AND source_name = ? AND slot = ?",
                rusqlite::params![name, norm_source_type, norm_source_name, slot],
                |row| row.get(0),
            )
            .to_db_result()?;

        // Persist desktop entry path when provided (schema v5 package_desktop_entries)
        if let Some(de_path) = desktop_entry_path {
            let de_repo = PackageDesktopEntryRepository::new(&self.db);
            de_repo.delete_by_package_id(pkg_id)?;
            let entry = PackageDesktopEntry::new(pkg_id, name.to_string(), de_path.to_string());
            de_repo.insert(&entry)?;
        }

        Ok(pkg_id)
    }

    /// Update package version after update.
    ///
    /// Scoped to a single `(name, slot)` row. The slot is required because
    /// the same name can be installed in multiple slots, and updating one
    /// slot must not silently rewrite the `version` of any other slot
    /// sharing the name.
    pub fn update_package_version(
        &self,
        name: &str,
        slot: &str,
        new_version: &str,
    ) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE packages SET version = ?, updated_at = ?, last_checked_at = ? WHERE name = ? AND slot = ? AND status = 'installed'",
                rusqlite::params![new_version, Timestamp::now().to_rfc3339(), Timestamp::now().to_rfc3339(), name, slot],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Update latest available version for a package.
    pub fn update_package_latest(&self, name: &str, latest_version: &str) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE packages SET latest_available = ?, last_checked_at = ? WHERE name = ? AND status = 'installed'",
                rusqlite::params![latest_version, Timestamp::now().to_rfc3339(), name],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Update latest available version for all packages from a specific repository.
    pub fn update_packages_by_repo_latest(
        &self,
        repo_name: &str,
        latest_version: &str,
    ) -> Result<(), IiError> {
        self.db
            .execute(
                "UPDATE packages SET latest_available = ?, last_checked_at = ? WHERE source_name = ? AND status = 'installed'",
                rusqlite::params![latest_version, Timestamp::now().to_rfc3339(), repo_name],
            )
            .to_db_result()?;
        Ok(())
    }

    /// Get all installed packages.
    pub fn list_packages(&self) -> Result<Vec<PackageInfo>, IiError> {
        let mut stmt = self.db.prepare(
            "SELECT p.id, p.name, p.version, COALESCE(r.name, p.source_name) as repo_name, p.install_mode,
                    p.installed_at as install_date, p.last_checked_at as last_checked,
                    p.latest_available, p.install_path as install_dir,
                    p.launcher_path, p.source_type as source, p.slot
            FROM packages p
            LEFT JOIN repositories r ON p.repository_id = r.id
            WHERE p.status = 'installed'
            ORDER BY p.name, p.source_type, p.source_name, p.slot"
        ).to_db_result()?;

        let rows = stmt
            .query_map([], |row| {
                Ok(PackageInfo {
                    id: row.get("id")?,
                    name: row.get("name")?,
                    version: row.get("version")?,
                    repo_name: row.get("repo_name")?,
                    install_mode: row.get("install_mode")?,
                    install_date: row.get("install_date")?,
                    last_checked: row.get("last_checked")?,
                    latest_available: row.get("latest_available")?,
                    install_dir: row.get("install_dir")?,
                    launcher_path: row.get("launcher_path")?,
                    desktop_entry_path: None, // Loaded separately from package_desktop_entries
                    source: row.get("source")?, // source_type
                    slot: row.get("slot")?,
                })
            })
            .to_db_result()?;

        let mut packages = Vec::new();
        for pkg in rows {
            packages.push(pkg.to_db_result()?);
        }

        packages.sort_by(|a, b| {
            a.name
                .cmp(&b.name)
                .then_with(|| a.source.cmp(&b.source))
                .then_with(|| a.slot.cmp(&b.slot))
        });

        Ok(packages)
    }

    /// List packages filtered by source type
    pub fn list_packages_by_source(&self, source_type: &str) -> Result<Vec<PackageInfo>, IiError> {
        let mut stmt = self.db.prepare(
            "SELECT p.id, p.name, p.version, COALESCE(r.name, p.source_name) as repo_name, p.install_mode,
                    p.installed_at as install_date, p.last_checked_at as last_checked,
                    p.latest_available, p.install_path as install_dir,
                    p.launcher_path, p.source_type as source, p.slot
            FROM packages p
            LEFT JOIN repositories r ON p.repository_id = r.id
            WHERE p.status = 'installed' AND p.source_type = ?
            ORDER BY p.name, p.slot"
        ).to_db_result()?;

        let rows = stmt
            .query_map([source_type], |row| {
                Ok(PackageInfo {
                    id: row.get("id")?,
                    name: row.get("name")?,
                    version: row.get("version")?,
                    repo_name: row.get("repo_name")?,
                    install_mode: row.get("install_mode")?,
                    install_date: row.get("install_date")?,
                    last_checked: row.get("last_checked")?,
                    latest_available: row.get("latest_available")?,
                    install_dir: row.get("install_dir")?,
                    launcher_path: row.get("launcher_path")?,
                    desktop_entry_path: None, // Loaded separately from package_desktop_entries
                    source: row.get("source")?, // source_type
                    slot: row.get("slot")?,
                })
            })
            .to_db_result()?;

        let mut packages = Vec::new();
        for pkg in rows {
            packages.push(pkg.to_db_result()?);
        }

        Ok(packages)
    }

    /// Get a specific package by name.
    pub fn get_package(&self, name: &str) -> Result<Option<PackageInfo>, IiError> {
        let mut stmt = self.db.prepare(
            "SELECT p.id, p.name, p.version, COALESCE(r.name, p.source_name) as repo_name, p.install_mode,
                    p.installed_at as install_date, p.last_checked_at as last_checked,
                    p.latest_available, p.install_path as install_dir,
                    p.launcher_path, p.source_type as source, p.slot
            FROM packages p
            LEFT JOIN repositories r ON p.repository_id = r.id
            WHERE p.name = ? AND p.status = 'installed'
            ORDER BY p.is_default DESC, p.slot
            LIMIT 1"
        ).to_db_result()?;

        let result = stmt.query_row([name], |row| {
            Ok(PackageInfo {
                id: row.get("id")?,
                name: row.get("name")?,
                version: row.get("version")?,
                repo_name: row.get("repo_name")?,
                install_mode: row.get("install_mode")?,
                install_date: row.get("install_date")?,
                last_checked: row.get("last_checked")?,
                latest_available: row.get("latest_available")?,
                install_dir: row.get("install_dir")?,
                launcher_path: row.get("launcher_path")?,
                desktop_entry_path: None,   // Loaded separately
                source: row.get("source")?, // source_type
                slot: row.get("slot")?,
            })
        });

        match result {
            Ok(pkg) => Ok(Some(pkg)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(IiError::DatabaseError(e)),
        }
    }

    /// Remove a package record.
    pub fn remove_package(&self, name: &str) -> Result<(), IiError> {
        self.db
            .execute(
                "DELETE FROM packages WHERE name = ? AND status = 'installed'",
                [name],
            )
            .to_db_result()?;
        Ok(())
    }
}

fn parse_operation_row(row: &Row<'_>) -> rusqlite::Result<Operation> {
    let action_str: String = row.get("action")?;
    let action = action_str.parse().map_err(|e: String| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            Type::Text,
            Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
        )
    })?;

    let source_str: String = row.get("source_type")?;
    let source = source_str.parse().map_err(|e: String| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            Type::Text,
            Box::new(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
        )
    })?;

    let timestamp_str: String = row.get("timestamp")?;
    let timestamp =
        timestamp_str
            .parse()
            .map_err(|e: crate::core::time::ParseTimestampError| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    Type::Text,
                    Box::new(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        e.to_string(),
                    )),
                )
            })?;

    let details_json: Option<String> = row.get("details")?;
    let details = match details_json {
        Some(raw) => Some(serde_json::from_str::<OperationDetails>(&raw).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(
                0,
                Type::Text,
                Box::new(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    e.to_string(),
                )),
            )
        })?),
        None => None,
    };

    let undone_at = match row.get::<_, Option<String>>("undone_at")? {
        Some(value) => Some(value.parse().map_err(
            |e: crate::core::time::ParseTimestampError| {
                rusqlite::Error::FromSqlConversionFailure(
                    0,
                    Type::Text,
                    Box::new(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        e.to_string(),
                    )),
                )
            },
        )?),
        None => None,
    };

    Ok(Operation {
        id: row.get("id")?,
        action,
        package: row.get("package")?,
        source,
        slot: row.get("slot")?,
        version: row.get("version")?,
        details,
        timestamp,
        success: row.get::<_, i32>("success")? != 0,
        output: row.get("output")?,
        undone: row.get::<_, i32>("undone")? != 0,
        undone_at,
        undone_by_id: row.get("undone_by_id")?,
        command: row.get("command")?,
    })
}

fn source_to_db(source: &PackageSource) -> &'static str {
    match source {
        PackageSource::Native => "sys",
        PackageSource::CrossDeb => "deb",
        PackageSource::CrossRpm => "rpm",
        PackageSource::CrossZst => "zst",
        PackageSource::Tar => "tar",
        PackageSource::GitHub => "git-github",
        PackageSource::GitLab => "git-gitlab",
        PackageSource::AppImage => "app",
        PackageSource::Flatpak => "fpk",
        PackageSource::Url => "url",
        PackageSource::Language => "language",
    }
}

/// Version comparison result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionCompare {
    /// First version is greater (update available)
    Greater,
    /// Versions are equal (up to date)
    Equal,
    /// Second version is greater (outdated repo)
    Lesser,
}

/// Compare two version strings handling different package formats.
///
/// Supports:
/// - RPM versions (with tilde and caret separators)
/// - DEB versions (with epoch and debian revision)
/// - SemVer (major.minor.patch[-prerelease][+build])
/// - Plain version strings
pub fn compare_versions(current: &str, latest: &str) -> VersionCompare {
    if current == latest {
        return VersionCompare::Equal;
    }

    // Try parsing as RPM version
    if let Some(result) = compare_rpm_versions(current, latest) {
        return result;
    }

    // Try parsing as DEB version
    if let Some(result) = compare_deb_versions(current, latest) {
        return result;
    }

    // Try parsing as semver
    if let Some(result) = compare_semver(current, latest) {
        return result;
    }

    // Fallback: simple string comparison
    if latest > current {
        VersionCompare::Greater
    } else {
        VersionCompare::Lesser
    }
}

/// Compare RPM version strings
fn compare_rpm_versions(current: &str, latest: &str) -> Option<VersionCompare> {
    // RPM version format: [epoch:]version[-release]
    let parse_rpm = |s: &str| {
        let parts: Vec<&str> = s.splitn(2, ':').collect();
        let epoch = if parts.len() == 2 {
            parts[0].parse::<u64>().ok()
        } else {
            None
        };
        let version_release: Vec<&str> = if parts.len() == 2 { parts[1] } else { parts[0] }
            .splitn(2, '-')
            .collect();
        let version = version_release.first().copied().unwrap_or(s);
        let release = version_release.get(1).copied();
        (epoch, version.to_string(), release.map(|s| s.to_string()))
    };

    let (cur_epoch, cur_version, cur_release) = parse_rpm(current);
    let (lat_epoch, lat_version, lat_release) = parse_rpm(latest);

    // Compare epoch first
    if cur_epoch != lat_epoch {
        let cur_e = cur_epoch.unwrap_or(0);
        let lat_e = lat_epoch.unwrap_or(0);
        if lat_e > cur_e {
            return Some(VersionCompare::Greater);
        } else {
            return Some(VersionCompare::Lesser);
        }
    }

    // Compare version using dpkg comparison algorithm
    let version_cmp = compare_version_strings(cur_version.as_str(), lat_version.as_str());
    if version_cmp != 0 {
        return Some(if version_cmp > 0 {
            VersionCompare::Lesser
        } else {
            VersionCompare::Greater
        });
    }

    // Compare release
    let cur_rel = cur_release.as_deref().unwrap_or("");
    let lat_rel = lat_release.as_deref().unwrap_or("");
    let release_cmp = compare_version_strings(cur_rel, lat_rel);

    Some(if release_cmp > 0 {
        VersionCompare::Lesser
    } else if release_cmp < 0 {
        VersionCompare::Greater
    } else {
        // If still equal but strings differ, use latest > current
        if latest > current {
            VersionCompare::Greater
        } else {
            VersionCompare::Lesser
        }
    })
}

/// Compare DEB version strings using dpkg comparison algorithm
fn compare_deb_versions(current: &str, latest: &str) -> Option<VersionCompare> {
    // DEB version format: [epoch:]upstream_version[-debian_revision]
    let parse_deb = |s: &str| {
        let parts: Vec<&str> = s.splitn(2, ':').collect();
        let epoch = if parts.len() == 2 {
            parts[0].parse::<u64>().ok()
        } else {
            None
        };
        let version = if parts.len() == 2 { parts[1] } else { parts[0] };
        (epoch, version.to_string())
    };

    let (cur_epoch, cur_version) = parse_deb(current);
    let (lat_epoch, lat_version) = parse_deb(latest);

    // Compare epoch first
    if cur_epoch != lat_epoch {
        let cur_e = cur_epoch.unwrap_or(0);
        let lat_e = lat_epoch.unwrap_or(0);
        if lat_e > cur_e {
            return Some(VersionCompare::Greater);
        } else {
            return Some(VersionCompare::Lesser);
        }
    }

    // Compare using dpkg-style version comparison
    let cmp = compare_version_strings(cur_version.as_str(), lat_version.as_str());

    Some(if cmp > 0 {
        VersionCompare::Lesser
    } else if cmp < 0 || latest > current {
        VersionCompare::Greater
    } else {
        VersionCompare::Lesser
    })
}

/// Compare semantic versions
fn compare_semver(current: &str, latest: &str) -> Option<VersionCompare> {
    // Remove build metadata for comparison
    let clean = |s: &str| -> String { s.split('+').next().unwrap_or(s).to_string() };

    let cur_clean = clean(current);
    let lat_clean = clean(latest);

    // Parse major.minor.patch
    let parse_semver = |s: &str| -> Option<(u64, u64, u64, String)> {
        let parts: Vec<&str> = s.splitn(4, '.').collect();
        if parts.len() >= 3 {
            let major = parts[0].parse().ok()?;
            let minor = parts[1].parse().ok()?;
            let patch = parts[2].parse().ok()?;
            let prerelease = parts.get(3).map(|s| s.to_string()).unwrap_or_default();
            Some((major, minor, patch, prerelease))
        } else {
            None
        }
    };

    if let (Some(cur), Some(lat)) = (parse_semver(&cur_clean), parse_semver(&lat_clean)) {
        // Compare major.minor.patch
        if lat.0 != cur.0 {
            return Some(if lat.0 > cur.0 {
                VersionCompare::Greater
            } else {
                VersionCompare::Lesser
            });
        }
        if lat.1 != cur.1 {
            return Some(if lat.1 > cur.1 {
                VersionCompare::Greater
            } else {
                VersionCompare::Lesser
            });
        }
        if lat.2 != cur.2 {
            return Some(if lat.2 > cur.2 {
                VersionCompare::Greater
            } else {
                VersionCompare::Lesser
            });
        }

        // Pre-release comparison: pre-release < release
        let cur_has_pre = !cur.3.is_empty();
        let lat_has_pre = !lat.3.is_empty();

        if cur_has_pre && !lat_has_pre {
            return Some(VersionCompare::Lesser);
        } else if !cur_has_pre && lat_has_pre {
            return Some(VersionCompare::Greater);
        } else if cur_has_pre && lat_has_pre {
            // Compare pre-release strings
            let cmp = compare_version_strings(&cur.3, &lat.3);
            return Some(if cmp > 0 {
                VersionCompare::Lesser
            } else {
                VersionCompare::Greater
            });
        }

        return Some(VersionCompare::Equal);
    }

    None
}

/// Compare version strings using dpkg-style algorithm.
/// Returns: 0 if equal, >0 if a > b, <0 if a < b
fn compare_version_strings(a: &str, b: &str) -> i32 {
    let a = a.trim();
    let b = b.trim();

    if a == b {
        return 0;
    }

    let mut a_iter = a.chars().peekable();
    let mut b_iter = b.chars().peekable();

    while let (Some(a_char), Some(b_char)) = (a_iter.peek(), b_iter.peek()) {
        if a_char.is_ascii_alphanumeric() && b_char.is_ascii_alphanumeric() {
            // Compare alphanumeric sequences
            let a_seq: String = a_iter
                .by_ref()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            let b_seq: String = b_iter
                .by_ref()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();

            // Try numeric comparison first
            if let (Ok(a_num), Ok(b_num)) = (a_seq.parse::<u64>(), b_seq.parse::<u64>()) {
                if a_num != b_num {
                    return a_num.cmp(&b_num) as i32;
                }
            } else {
                // Lexicographic comparison
                match a_seq.cmp(&b_seq) {
                    std::cmp::Ordering::Greater => return 1,
                    std::cmp::Ordering::Less => return -1,
                    _ => {}
                }
            }
        } else if *a_char == *b_char {
            a_iter.next();
            b_iter.next();
        } else {
            // Handle special characters: ~ < < = > ~
            // In dpkg: ~ sorts before nothing
            let a_special = *a_char == '~';
            let b_special = *b_char == '~';

            if a_special && !b_special {
                return -1;
            } else if !a_special && b_special {
                return 1;
            } else {
                return a_char.cmp(b_char) as i32;
            }
        }
    }

    // Handle remaining characters
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn setup_test_history(dir: &tempfile::TempDir) -> Result<History, Box<dyn std::error::Error>> {
        let db_path = dir.path().join("test.db");
        let history = History::new(&db_path)?;
        crate::core::schema::SchemaManager::initialize(&history.db)?;
        Ok(history)
    }

    fn insert_test_package(
        history: &History,
        name: &str,
        version: &str,
        source_type: &str,
        source_name: &str,
        install_mode: &str,
        install_path: &str,
        slot: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        history.db.execute(
            "INSERT INTO packages (name, version, source_type, source_name, install_mode, install_path, slot, status)
             VALUES (?, ?, ?, ?, ?, ?, ?, 'installed')",
            rusqlite::params![name, version, source_type, source_name, install_mode, install_path, slot],
        )?;
        Ok(())
    }

    #[test]
    fn test_history_operations_and_undo_redo() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        let id = history.record_install("vim")?;
        assert!(id > 0);

        let op = history.get_undo_operation(Some(id))?;
        let undo_id = history.record_undo(&op)?;
        assert!(undo_id > id);

        let now_undone = history.get(id)?;
        assert!(now_undone.undone);
        assert_eq!(now_undone.undone_by_id, Some(undo_id));

        let redo_target = history.get_redo_operation(Some(id))?;
        let redo_id = history.record_redo(&redo_target)?;
        assert!(redo_id > undo_id);

        let redone = history.get(id)?;
        assert!(!redone.undone);
        assert!(redone.undone_by_id.is_none());

        Ok(())
    }

    #[test]
    fn test_history_count_and_clear() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        assert_eq!(history.count()?, 0);

        history.record_install("vim")?;
        history.record_remove("vim")?;

        assert_eq!(history.count()?, 2);

        history.clear()?;
        assert_eq!(history.count()?, 0);
        assert!(history.list(None)?.is_empty());

        Ok(())
    }

    #[test]
    fn test_history_package_history_and_output() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        let id = history.record(Action::Install, "vim", false, Some("dependency error"))?;
        history.record(Action::Remove, "vim", true, None)?;
        history.record_install("curl")?;

        let op = history.get(id)?;
        assert!(!op.success);
        assert_eq!(op.output.as_deref(), Some("dependency error"));
        assert_eq!(op.source, PackageSource::Native);

        let vim_ops = history.get_package_history("vim")?;
        assert_eq!(vim_ops.len(), 2);
        assert_eq!(vim_ops[0].package, "vim");
        assert_eq!(vim_ops[1].package, "vim");

        Ok(())
    }

    #[test]
    fn test_history_list_filtered_applies_package_action_and_source_filters(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        history.record_install("vim")?;
        history.record_remove("vim")?;
        history.record_install_appimage("bat", None, Some("1.0.0"), None)?;

        let install_native = history.list_filtered(
            Some(10),
            Some("vim"),
            Some(Action::Install),
            Some(PackageSource::Native),
        )?;
        assert_eq!(install_native.len(), 1);
        assert_eq!(install_native[0].package, "vim");
        assert_eq!(install_native[0].action, Action::Install);
        assert_eq!(install_native[0].source, PackageSource::Native);

        let appimage_only = history.list_filtered(
            Some(10),
            None,
            Some(Action::InstallAppImage),
            Some(PackageSource::AppImage),
        )?;
        assert_eq!(appimage_only.len(), 1);
        assert_eq!(appimage_only[0].package, "bat");

        Ok(())
    }

    #[test]
    fn test_record_remove_for_installed_uses_install_details(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        insert_test_package(
            &history,
            "bat",
            "1.0.0",
            "appimage",
            "appimage",
            "user",
            "/opt/ii/apps/bat",
            "nightly",
        )?;

        history.record_install_appimage(
            "bat",
            Some("nightly"),
            Some("1.0.0"),
            Some(OperationDetails::appimage(
                "https://example.com/bat.AppImage",
                Some("https://example.com/bat-1.0.0.AppImage".to_string()),
                Some("/opt/ii/apps/bat.AppImage".to_string()),
                Some("/usr/local/bin/bat".to_string()),
                Some("/usr/local/share/applications/bat.desktop".to_string()),
            )),
        )?;

        let remove_id = history.record_remove_for_installed("bat", Some("nightly"))?;
        let remove_op = history.get(remove_id)?;

        assert_eq!(remove_op.source, PackageSource::AppImage);
        assert_eq!(remove_op.slot, "nightly");
        assert!(matches!(
            remove_op.details,
            Some(OperationDetails::AppImage(_))
        ));

        Ok(())
    }

    #[test]
    fn test_last_undoable_and_last_undone_helpers() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        let id1 = history.record_install("a")?;
        let id2 = history.record_install("b")?;
        assert!(id2 > id1);

        let last = history.get_last_undoable()?.unwrap();
        assert_eq!(last.id, id2);

        let undone = history.get_undo_operation(Some(id2))?;
        history.record_undo(&undone)?;

        let last_undone = history.get_last_undone()?.unwrap();
        assert_eq!(last_undone.id, id2);

        Ok(())
    }

    #[test]
    fn test_package_info_round_trip() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        // Record a package
        let id = history.record_package(
            "test-repo",
            "vscode",
            "1.95.0",
            "user",
            Some("/opt/ii/apps/vscode"),
            Some("/usr/local/bin/code"),
            Some("/usr/local/share/applications/code.desktop"),
            "manual",
            "default",
        )?;
        assert!(id > 0);

        // Get the package
        let pkg = history.get_package("vscode")?.unwrap();
        assert_eq!(pkg.name, "vscode");
        assert_eq!(pkg.version, "1.95.0");
        assert_eq!(pkg.repo_name, "test-repo");
        assert_eq!(pkg.install_mode, "user");
        assert_eq!(pkg.install_dir.as_deref(), Some("/opt/ii/apps/vscode"));
        assert!(!pkg.has_update());

        // Update latest available
        history.update_package_latest("vscode", "1.96.0")?;
        let pkg = history.get_package("vscode")?.unwrap();
        assert_eq!(pkg.latest_available.as_deref(), Some("1.96.0"));
        assert!(pkg.has_update());

        // Update version
        history.update_package_version("vscode", "default", "1.96.0")?;
        let pkg = history.get_package("vscode")?.unwrap();
        assert_eq!(pkg.version, "1.96.0");
        assert!(!pkg.has_update());

        // List packages
        let packages = history.list_packages()?;
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].name, "vscode");

        // Remove package
        history.remove_package("vscode")?;
        assert!(history.get_package("vscode")?.is_none());

        Ok(())
    }

    #[test]
    fn test_update_package_version_is_scoped_to_slot() -> Result<(), Box<dyn std::error::Error>> {
        // Regression test for the multi-slot version pollution bug:
        // `ii up git:opencode` against a user with 5 opencode slots used to
        // call `update_package_version("opencode", "1.18.3")` which had no
        // slot filter in its WHERE clause, so every opencode row was
        // rewritten to 1.18.3 even though only one slot's binary was
        // actually downloaded. The fix scopes the UPDATE to a single slot.
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        // Three rows for the same package name, three distinct slots.
        insert_test_package(
            &history,
            "opencode",
            "1.17.13",
            "git-github",
            "anomalyco/opencode",
            "user",
            "/opt/ii/apps/opencode",
            "default",
        )?;
        insert_test_package(
            &history,
            "opencode",
            "1.17.13",
            "git-github",
            "anomalyco/opencode",
            "user",
            "/opt/ii/apps/opencode-musl",
            "musl",
        )?;
        insert_test_package(
            &history,
            "opencode",
            "1.17.13",
            "git-github",
            "anomalyco/opencode",
            "user",
            "/opt/ii/apps/opencode-oc-desktop",
            "oc-desktop",
        )?;

        // Updating the "default" slot must NOT touch the other two rows.
        history.update_package_version("opencode", "default", "1.18.3")?;

        let default_row = history
            .get_package("opencode")?
            .expect("default slot row should still exist");
        assert_eq!(
            default_row.slot, "default",
            "get_package should return the default slot first"
        );
        assert_eq!(default_row.version, "1.18.3");

        // Walk the full list to confirm the other slots are untouched.
        let all = history.list_packages()?;
        let by_slot: std::collections::HashMap<String, String> = all
            .iter()
            .filter(|p| p.name == "opencode")
            .map(|p| (p.slot.clone(), p.version.clone()))
            .collect();

        assert_eq!(
            by_slot.get("default").map(String::as_str),
            Some("1.18.3"),
            "default slot should be at the new version"
        );
        assert_eq!(
            by_slot.get("musl").map(String::as_str),
            Some("1.17.13"),
            "musl slot must be untouched (was polluted by the pre-fix code)"
        );
        assert_eq!(
            by_slot.get("oc-desktop").map(String::as_str),
            Some("1.17.13"),
            "oc-desktop slot must be untouched (was polluted by the pre-fix code)"
        );

        // A subsequent call for the "musl" slot should update only that row.
        history.update_package_version("opencode", "musl", "1.18.3")?;
        let all = history.list_packages()?;
        let by_slot: std::collections::HashMap<String, String> = all
            .iter()
            .filter(|p| p.name == "opencode")
            .map(|p| (p.slot.clone(), p.version.clone()))
            .collect();
        assert_eq!(by_slot.get("default").map(String::as_str), Some("1.18.3"));
        assert_eq!(by_slot.get("musl").map(String::as_str), Some("1.18.3"));
        assert_eq!(
            by_slot.get("oc-desktop").map(String::as_str),
            Some("1.17.13"),
            "oc-desktop slot must still be untouched after a separate update"
        );

        // Updating a slot that does not exist must not error and must not
        // affect any existing row.
        history.update_package_version("opencode", "nonexistent", "9.9.9")?;
        let all = history.list_packages()?;
        let by_slot: std::collections::HashMap<String, String> = all
            .iter()
            .filter(|p| p.name == "opencode")
            .map(|p| (p.slot.clone(), p.version.clone()))
            .collect();
        assert_eq!(by_slot.get("default").map(String::as_str), Some("1.18.3"));
        assert_eq!(by_slot.get("musl").map(String::as_str), Some("1.18.3"));
        assert_eq!(
            by_slot.get("oc-desktop").map(String::as_str),
            Some("1.17.13")
        );

        Ok(())
    }

    #[test]
    fn test_record_package_defaults_null_install_path() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        // Cross/RPM installs often pass no install_dir; install_path is NOT NULL.
        let id = history.record_package(
            "mullvad",
            "mullvad-vpn",
            "2026.3",
            "system",
            None,
            None,
            None,
            "rpm",
            "default",
        )?;
        assert!(id > 0);

        let pkg = history.get_package("mullvad-vpn")?.unwrap();
        assert_eq!(pkg.install_dir.as_deref(), Some("/usr"));
        // Short "rpm" must land as packages-table canonical "cross-rpm".
        assert_eq!(pkg.source.as_str(), "cross-rpm");

        let id_user = history.record_package(
            "local",
            "user-app",
            "1.0",
            "user",
            Some(""),
            None,
            None,
            "deb",
            "default",
        )?;
        assert!(id_user > 0);
        let user_pkg = history.get_package("user-app")?.unwrap();
        assert_eq!(user_pkg.install_dir.as_deref(), Some("~/.local"));
        assert_eq!(user_pkg.source.as_str(), "cross-deb");

        Ok(())
    }

    #[test]
    fn test_normalize_source_values_maps_short_cli_types() {
        assert_eq!(
            normalize_source_values("rpm", ""),
            ("cross-rpm".to_string(), "cross-rpm".to_string())
        );
        assert_eq!(
            normalize_source_values("deb", "mullvad"),
            ("cross-deb".to_string(), "mullvad".to_string())
        );
        assert_eq!(
            normalize_source_values("zst", ""),
            ("cross-zst".to_string(), "cross-zst".to_string())
        );
        assert_eq!(
            normalize_source_values("sys", ""),
            ("native".to_string(), "native".to_string())
        );
        assert_eq!(
            normalize_source_values("cross-rpm", "my-repo"),
            ("cross-rpm".to_string(), "my-repo".to_string())
        );
    }

    /// Legacy DBs still enforce a packages.source_type CHECK of long forms only.
    /// Ensure short CLI tags from cross install (rpm/deb/zst) still insert.
    #[test]
    fn test_record_package_survives_legacy_source_type_check(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let db_path = dir.path().join("legacy.db");
        // Pre-create packages with the live CHECK (CREATE IF NOT EXISTS will not replace it).
        {
            let conn = Connection::open(&db_path)?;
            conn.execute_batch(
                "CREATE TABLE packages (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL,
                    version TEXT NOT NULL,
                    source_type TEXT NOT NULL CHECK (
                        source_type IN (
                            'native', 'git', 'github', 'gitlab', 'git-github', 'git-gitlab',
                            'tar', 'url', 'local', 'manual', 'appimage', 'flatpak',
                            'cross-deb', 'cross-rpm', 'cross-zst'
                        )
                    ),
                    source_name TEXT NOT NULL,
                    repository_id INTEGER,
                    install_mode TEXT NOT NULL,
                    slot TEXT NOT NULL DEFAULT 'default',
                    install_path TEXT NOT NULL,
                    launcher_path TEXT,
                    installed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                    last_checked_at TEXT,
                    latest_available TEXT,
                    is_default INTEGER NOT NULL DEFAULT 0,
                    is_self INTEGER NOT NULL DEFAULT 0,
                    status TEXT NOT NULL DEFAULT 'installed',
                    UNIQUE(name, source_type, source_name, slot)
                );",
            )?;
        }

        let history = History::new(&db_path)?;
        let id = history.record_package(
            "mullvad",
            "mullvad-vpn",
            "2026.3",
            "system",
            None,
            None,
            None,
            "rpm", // short form that would fail the CHECK without normalization
            "default",
        )?;
        assert!(id > 0);

        let stored: String = history.db.query_row(
            "SELECT source_type FROM packages WHERE name = ?",
            ["mullvad-vpn"],
            |row| row.get(0),
        )?;
        assert_eq!(stored, "cross-rpm");
        Ok(())
    }

    #[test]
    fn test_package_info_multiple_repos() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        // Record packages from different repositories
        history.record_package(
            "repo1",
            "app1",
            "1.0.0",
            "user",
            Some("/opt/app1"),
            None,
            None,
            "manual",
            "default",
        )?;

        history.record_package(
            "repo2",
            "app2",
            "2.0.0",
            "system",
            Some("/opt/app2"),
            None,
            None,
            "manual",
            "default",
        )?;

        let packages = history.list_packages()?;
        assert_eq!(packages.len(), 2);

        let app1 = history.get_package("app1")?.unwrap();
        assert_eq!(app1.repo_name, "repo1");
        assert_eq!(app1.install_mode, "user");

        let app2 = history.get_package("app2")?.unwrap();
        assert_eq!(app2.repo_name, "repo2");
        assert_eq!(app2.install_mode, "system");

        Ok(())
    }

    #[test]
    fn upsert_git_package_metadata_handles_not_null_checksum_column(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        history.upsert_git_package_metadata(
            "opencode",
            "git-github",
            "https://github.com/anomalyco/opencode",
            "v1.14.18",
            None,
            "/home/user/.local/share/ii/apps/opencode",
            "/home/user/.local/bin/opencode",
            None,
            None,
            false,
            Some("opencode-linux-x64.tar.gz"),
            Some("TarGz"),
            "default",
        )?;

        // Verify the package was created in packages table
        // Note: source_type is normalized to "git-github" in the database
        let count: i64 = history.db.query_row(
            "SELECT COUNT(*) FROM packages WHERE name = 'opencode' AND source_type = 'git-github'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(count, 1);

        // Verify checksum in git_package_details table (should be NULL)
        let checksum: Option<String> = history.db.query_row(
            "SELECT checksum FROM git_package_details WHERE package_id = (SELECT id FROM packages WHERE name = 'opencode') LIMIT 1",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(checksum, None);

        Ok(())
    }

    #[test]
    fn upsert_git_package_metadata_migrates_legacy_unique_constraint_for_slots(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        history.upsert_git_package_metadata(
            "opencode",
            "git-github",
            "https://github.com/anomalyco/opencode",
            "v1.14.18",
            None,
            "/home/user/.local/share/ii/apps/opencode",
            "/home/user/.local/bin/opencode",
            None,
            None,
            false,
            Some("opencode-linux-x64.tar.gz"),
            Some("TarGz"),
            "default",
        )?;

        history.upsert_git_package_metadata(
            "opencode",
            "git-github",
            "https://github.com/anomalyco/opencode",
            "v1.14.18",
            Some(""),
            "/home/user/.local/share/ii/apps/opencode-musl",
            "/home/user/.local/bin/opencode-musl",
            None,
            Some(""),
            false,
            Some("opencode-linux-x64-musl.tar.gz"),
            Some("TarGz"),
            "musl",
        )?;

        // Verify two packages were created with different slots
        // Note: source_type is normalized to "git-github" in the database
        let count: i64 = history.db.query_row(
            "SELECT COUNT(*) FROM packages WHERE name = 'opencode' AND source_type = 'git-github'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(count, 2);

        let mut stmt = history
            .db
            .prepare("SELECT slot FROM packages WHERE name = 'opencode' ORDER BY slot")?;
        let slots: Vec<String> = stmt
            .query_map([], |row| row.get(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        assert_eq!(slots, vec!["default".to_string(), "musl".to_string()]);

        Ok(())
    }

    #[test]
    fn test_update_packages_by_repo_latest() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        // Record multiple packages from the same repository
        history.record_package(
            "vscode-repo",
            "vscode",
            "1.95.0",
            "user",
            Some("/opt/vscode"),
            None,
            None,
            "manual",
            "default",
        )?;

        history.record_package(
            "vscode-repo",
            "code-insiders",
            "1.95.0",
            "user",
            Some("/opt/code-insiders"),
            None,
            None,
            "manual",
            "default",
        )?;

        // Record a package from a different repository
        history.record_package(
            "other-repo",
            "other-package",
            "1.0.0",
            "user",
            Some("/opt/other"),
            None,
            None,
            "manual",
            "default",
        )?;

        // Update all packages from vscode-repo
        history.update_packages_by_repo_latest("vscode-repo", "1.96.0")?;

        // Verify that packages from vscode-repo were updated
        let vscode = history.get_package("vscode")?.unwrap();
        assert_eq!(vscode.latest_available.as_deref(), Some("1.96.0"));
        assert!(vscode.has_update());

        let code_insiders = history.get_package("code-insiders")?.unwrap();
        assert_eq!(code_insiders.latest_available.as_deref(), Some("1.96.0"));
        assert!(code_insiders.has_update());

        // Verify that package from other-repo was NOT updated
        let other = history.get_package("other-package")?.unwrap();
        assert!(other.latest_available.is_none());
        assert!(!other.has_update());

        Ok(())
    }

    #[test]
    fn test_update_operations_are_selected_for_source_specific_undo(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let history = setup_test_history(&dir)?;

        // Record an install operation (undoable)
        let install_id = history.record_install("test-package")?;
        assert!(install_id > 0);

        // Record an update operation for source-specific undo validation.
        let update_id = history.record(Action::Update, "test-package", true, None)?;
        assert!(update_id > 0);

        // Verify that the install operation can be undone
        let install_op = history.get_undo_operation(Some(install_id))?;
        assert_eq!(install_op.id, install_id);
        assert!(install_op.action.is_undoable());

        let update_operation = history.get_undo_operation(Some(update_id))?;
        assert_eq!(update_operation.id, update_id);

        assert!(Action::Update.is_undoable());

        // A native system upgrade is not default-undoable because it cannot
        // be replayed as one version transition, so it does not block the
        // default undo of an earlier reversible action.
        history.record_with_meta(
            Action::Update,
            "system-upgrade",
            true,
            OperationMetaBuilder::new(PackageSource::Native)
                .details(OperationDetails::Update(UpdateDetails {
                    from_version: "multiple pre-update versions".to_string(),
                    to_version: "multiple updated versions".to_string(),
                    artifact_url: None,
                    flatpak_commit: None,
                    flatpak_from_commit: None,
                    package_manager: Some("apt".to_string()),
                }))
                .build(),
        )?;
        let default_undoable = history.get_last_undoable()?.unwrap();
        assert_eq!(default_undoable.id, install_id);

        // Verify that Action::Install.is_undoable() returns true
        assert!(Action::Install.is_undoable());
        assert!(Action::Remove.is_undoable());

        // A later install remains the newest undoable operation.
        history.record_install("another-package")?;
        let last_undoable = history.get_last_undoable()?.unwrap();
        assert_eq!(last_undoable.package, "another-package");
        assert!(!matches!(last_undoable.action, Action::Update));

        assert_eq!(Action::Update.reverse()?, Action::Update);

        // Verify that reverse() works for undoable actions
        assert!(matches!(Action::Install.reverse(), Ok(Action::Remove)));
        assert!(matches!(Action::Remove.reverse(), Ok(Action::Install)));

        Ok(())
    }
}

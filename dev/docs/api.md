# API Documentation

Developer reference for internal types, structures, and interfaces used throughout the ii codebase.

---

## Core Types

### Config

Configuration manager supporting user-local and system-wide modes.

**Location:** `src/config.rs`

```rust
pub enum ConfigMode {
    System,  // /etc/ii, /var/lib/ii — requires root
    User,    // ~/.config/ii, ~/.local/share/ii — no sudo
}

pub struct Config {
    pub root_dir: PathBuf,
    pub repos_dir: PathBuf,
    pub apps_dir: PathBuf,
    pub system_dir: PathBuf,
    pub user_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub cache: CacheConfig,
    pub keyrings_dir: PathBuf,
    pub db_path: PathBuf,
    pub log_path: PathBuf,
    pub build_root: PathBuf,
    pub journal_dir: PathBuf,
    pub loading_animation: LoadingAnimation,
    pub spinner_theme: SpinnerTheme,
    pub theme: ThemeName,
    pub spinner_min_message_interval_ms: u64,
    pub dry_run: bool,
    pub mode: ConfigMode,
    pub rate_limiter: Arc<RateLimiter>,
    pub worker_user: String,
    pub max_cache_versions: usize,
    pub git_format_preference: Option<String>,
}

impl Config {
    pub fn new() -> Result<Self>
    pub fn system() -> Result<Self>
    pub fn with_mode(mode: ConfigMode) -> Result<Self>
}
```

### RepoConfig

Repository configuration definition.

**Location:** `src/config.rs`

```rust
pub struct RepoConfig {
    pub name: String,
    pub repo_type: RepoType,
    pub url: String,
    pub enabled: bool,
    pub key_url: Option<String>,
}

impl RepoConfig {
    pub fn new(name: String, repo_type: RepoType, url: String) -> Self
}
```

### RepoType

Supported repository formats.

**Location:** `src/config.rs`

```rust
pub enum RepoType {
    Deb { dist: String, component: String },
    Rpm,
    Tarball { archive_type: String, install_path: String },
}
```

---

## Distribution Detection

### Distro

Detected Linux distribution.

**Location:** `src/backends/native/detect.rs`

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Distro {
    Debian,
    Ubuntu,
    LinuxMint,
    Pop,
    Fedora,
    RHEL,
    CentOS,
    Rocky,
    Alma,
    Arch,
    Manjaro,
    EndeavourOS,
    OpenSUSE,
    SUSE,
    SLED,
    SLES,
    Alpine,
}

impl Distro {
    pub fn detect() -> Result<Self>
    pub fn package_manager(&self) -> PackageManager
    pub fn detect_simple() -> String
}
```

### PackageManager

Supported package managers mapped from distribution detection.

**Location:** `src/backends/native/detect.rs`

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageManager {
    Apt,
    Dnf,
    Pacman,
    Zypper,
    Apk,
}

impl PackageManager {
    pub fn install_command(&self, packages: &[&str]) -> Vec<String>
    pub fn remove_command(&self, packages: &[&str]) -> Vec<String>
    pub fn update_command(&self) -> Vec<String>
    pub fn refresh_command(&self) -> Vec<String>
    pub fn upgrade_command(&self) -> Vec<String>
    pub fn purge_command(&self, packages: &[&str]) -> Vec<String>
    pub fn check_installed_command(&self, package: &str) -> Vec<String>
    pub fn update_includes_upgrade(&self) -> bool
}
```

---

## Package Manager Executor

### PackageManagerExecutor

Executes package manager commands as external processes via the CLI backend.

**Location:** `src/backends/native/mod.rs`

**Supported Package Managers:** apt, dnf, pacman, zypper, apk

```rust
pub struct PackageManagerExecutor {
    // fields are private
}

impl PackageManagerExecutor {
    pub fn new(config: &Config) -> Result<Self>
    pub fn with_pm(pm: PackageManager, config: &Config) -> Self
    pub fn with_sudo(mut self) -> Self
    pub fn with_dry_run(mut self) -> Self
    pub fn with_silent(mut self) -> Self
    pub fn with_animation(mut self, animation: LoadingAnimation) -> Self
    pub fn with_allowed_commands(mut self, commands: Option<Vec<String>>) -> Self
    pub fn with_executor(mut self, executor: Arc<dyn CommandExecutor>) -> Self

    pub async fn install(&self, packages: &[String]) -> Result<()>
    pub async fn remove(&self, packages: &[String]) -> Result<()>
    pub async fn purge(&self, packages: &[String]) -> Result<()>
    pub async fn update(&self) -> Result<()>
    pub async fn refresh(&self) -> Result<()>
    pub async fn upgrade(&self) -> Result<()>
    pub async fn check_installed(&self, package: &str) -> Result<bool>
    pub async fn search(&self, package: &str) -> Result<bool>
}
```

---

## History Database

### History

SQLite-based operation tracking with undo/redo capability.

**Location:** `src/core/history.rs`

```rust
pub struct History {
    db: Connection,
}

impl History {
    pub fn new(db_path: &Path) -> Result<Self>
    pub fn init(&self) -> Result<()>

    // Recording operations
    pub fn record(&self, action: Action, package: &str) -> Result<i64>
    pub fn record_with_meta(&self, action: Action, package: &str, meta: OperationMeta) -> Result<i64>
    pub fn record_install(&self, package: &str) -> Result<i64>
    pub fn record_install_native(&self, package: &str, repository: &str) -> Result<i64>
    pub fn record_install_cross(&self, package: &str, repo_name: &str, version: Option<&str>) -> Result<i64>
    pub fn record_install_git(&self, package: &str, repo_url: &str, version: Option<&str>) -> Result<i64>
    pub fn record_install_appimage(&self, package: &str, repo_url: &str, version: Option<&str>) -> Result<i64>
    pub fn record_install_flatpak(&self, package: &str, remote: &str, branch: &str) -> Result<i64>
    pub fn record_remove(&self, package: &str) -> Result<i64>
    pub fn record_remove_with_context(&self, package: &str, meta: OperationMeta) -> Result<i64>
    pub fn record_purge(&self, package: &str) -> Result<i64>
    pub fn record_update(&self, package: &str, output: Option<&str>) -> Result<i64>

    // Querying operations
    pub fn list(&self, limit: Option<usize>) -> Result<Vec<Operation>>
    pub fn list_filtered(&self, limit: Option<usize>, package: Option<&str>, action: Option<&str>, source: Option<&str>) -> Result<Vec<Operation>>
    pub fn get(&self, id: i64) -> Result<Operation>
    pub fn get_package_history(&self, package: &str) -> Result<Vec<Operation>>
    pub fn count(&self) -> Result<i64>

    // Undo/Redo
    pub fn undo(&mut self, id: i64) -> Result<Operation>
    pub fn redo(&mut self, id: Option<i64>) -> Result<Operation>
    pub fn get_last_undoable(&self) -> Result<Option<Operation>>
    pub fn get_last_undone(&self) -> Result<Option<Operation>>
    pub fn mark_undone(&self, id: i64, undone_by_id: i64) -> Result<()>
    pub fn mark_redone(&self, id: i64) -> Result<()>

    // Package tracking
    pub fn record_package(&self, name: &str, version: &str, repo_name: &str, install_mode: &str, source: &str, slot: &str) -> Result<i64>
    pub fn list_packages(&self) -> Result<Vec<PackageInfo>>
    pub fn get_package(&self, name: &str) -> Result<Option<PackageInfo>>
    pub fn remove_package(&self, name: &str) -> Result<()>
    pub fn update_package_version(&self, name: &str, new_version: &str) -> Result<()>
    pub fn update_package_latest(&self, name: &str, latest_version: &str) -> Result<()>
}
```

### Action

Operation types recorded in history.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
}
```

### Operation

Recorded history entry.

```rust
#[derive(Debug, Clone)]
pub struct Operation {
    pub id: i64,
    pub action: Action,
    pub package: String,
    pub source: PackageSource,
    pub slot: String,
    pub version: Option<String>,
    pub details: Option<OperationDetails>,
    pub timestamp: DateTime<Utc>,
    pub success: bool,
    pub output: Option<String>,
    pub undone: bool,
    pub undone_at: Option<DateTime<Utc>>,
    pub undone_by_id: Option<i64>,
}
```

### PackageInfo

Package information from the installed packages table.

```rust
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
```

---

## GPG Key Management

Module-level functions for GPG key operations.

**Location:** `src/infra/gpg.rs`

```rust
// Key storage
pub fn get_keyring_dir() -> PathBuf
pub fn ensure_keyring_dir() -> Result<PathBuf>
pub fn get_key_path(name: &str) -> Option<PathBuf>
pub fn key_exists(name: &str) -> bool
pub fn remove_key(name: &str) -> Result<()>
pub fn list_keys() -> Result<Vec<String>>

// Verification
pub fn verify_signature(signed_file: &Path, key_path: &Path) -> Result<bool>
pub fn verify_detached_signature(data_file: &Path, signature_file: &Path, key_path: &Path) -> Result<bool>
```

---

## Rate Limiting

### RateLimiter

Controls request frequency for repository and API access.

**Location:** `src/infra/rate_limit.rs`

```rust
pub struct RateLimiter { /* private */ }

impl RateLimiter {
    pub fn new(max_requests: usize, interval: Duration) -> Self
    pub async fn acquire(&self) -> Result<RateLimitPermit>
}
```

---

## Cross-Platform Operations

### CrossRefresher

Refreshes package metadata from configured repositories.

**Location:** `src/app/refresher.rs`

```rust
pub struct CrossRefresher { /* private */ }

impl CrossRefresher {
    pub fn new(config: &Config) -> Self
    pub async fn refresh_all(&self) -> Result<Vec<RefreshResult>>
}
```

### CrossUpdater

Checks for and applies cross-distro package updates.

**Location:** `src/app/updater.rs`

```rust
pub struct CrossUpdater { /* private */ }

impl CrossUpdater {
    pub fn new(config: &Config) -> Self
    pub async fn check_updates(&self) -> Result<Vec<UpdateInfo>>
    pub async fn update_packages(&self) -> Result<Vec<UpdateResult>>
}
```

---

## Repository Management

### RepoManager

Manages configured repositories and package lookups.

**Location:** `src/backends/cross/manager.rs`

```rust
pub struct RepoManager { /* private */ }

impl RepoManager {
    pub fn new(config: &Config) -> Self
    pub fn add(&self, repo: RepoConfig) -> Result<()>
    pub fn list(&self) -> Result<Vec<RepoConfig>>
    pub fn remove(&self, name: &str) -> Result<()>
    pub fn get(&self, name: &str) -> Result<RepoConfig>
    pub fn find_package(&self, package: &str) -> Result<(RepoConfig, PackageInfo)>
    pub async fn search_repo(&self, repo: &RepoConfig, package: &str) -> Result<Option<PackageInfo>>
    pub async fn list_packages(&self, repo: &RepoConfig) -> Result<Vec<PackageInfo>>
    pub fn enable(&self, name: &str) -> Result<()>
    pub fn disable(&self, name: &str) -> Result<()>
}
```

### PackageInfo

Package metadata from a repository.

**Location:** `src/backends/cross/manager.rs`

```rust
#[derive(Debug, Clone)]
pub struct PackageInfo {
    pub name: String,
    pub version: String,
    pub filename: String,
    pub sha256: Option<String>,
    pub url: String,
    pub repo_name: String,
}
```

### PackageType

Supported package file types.

**Location:** `src/core/models/package.rs`

```rust
#[derive(Debug, Clone)]
pub enum PackageType {
    Native,
    CrossDeb,
    CrossRpm,
    CrossTar,
    Git,
    AppImage,
    Flatpak,
}

impl PackageType {
    pub fn detect(package: &str) -> Result<Self>
}
```

---

## Package Builder

### MakepkgBuilder

PKGBUILD generation and makepkg integration for Arch Linux.

**Location:** `src/builder/pkgbuild.rs` and `src/builder/makepkg.rs`

```rust
// PKGBUILD generation
pub struct PkgBuildGenerator;

impl PkgBuildGenerator {
    pub fn generate_deb_pkgbuild(pkg_name: &str, pkg_info: &PackageInfo, deb_path: &Path) -> Result<String>
    pub fn generate_rpm_pkgbuild(pkg_name: &str, pkg_info: &PackageInfo, rpm_path: &Path) -> Result<String>
    pub fn generate_tarball_pkgbuild(pkg_name: &str, pkg_info: &PackageInfo, tarball_path: &Path) -> Result<String>
    pub fn generate_from_foreign(pkg_name: &str, version: &str, source_url: &str, pkg_path: &Path, repo: &RepoConfig) -> Result<String>
}

// makepkg execution
pub struct MakepkgBuilder;

impl MakepkgBuilder {
    pub async fn build(pkgbuild_path: &Path, noconfirm: bool) -> Result<PathBuf>
    pub async fn build_and_install(pkgbuild_path: &Path, noconfirm: bool) -> Result<()>
    pub async fn install(package_path: &Path, noconfirm: bool) -> Result<()>
}
```

---

## Error Handling

### IiError

Centralized error type for all ii operations.

**Location:** `src/core/errors.rs`

```rust
#[derive(Error, Debug)]
pub enum IiError {
    // Security
    #[error("Security Violation: {reason} (Context: {context})")]
    SecurityError { reason: String, context: String },
    #[error("Privilege Violation: {0}")]
    PrivilegeError(String),
    #[error("Integrity Check Failed: {0}")]
    IntegrityError(String),

    // Configuration
    #[error("Configuration not found at {0}")]
    ConfigNotFound(PathBuf),
    #[error("Failed to parse configuration: {0}")]
    ConfigParseError(String),
    #[error("Failed to save configuration: {0}")]
    ConfigSaveError(String),

    // Distribution detection
    #[error("Failed to detect Linux distribution")]
    DistroDetectionFailed,
    #[error("Unsupported distribution: {0}")]
    UnsupportedDistro(String),

    // Package manager
    #[error("Package manager not found for: {0}")]
    PackageManagerNotFound(String),
    #[error("Package operation failed: {0}")]
    PackageOperationFailed(String),
    #[error("Package {0} is not installed")]
    PackageNotInstalled(String),
    #[error("Package {0} is already installed")]
    PackageAlreadyInstalled(String),
    #[error("Command '{0}' not in allowed list")]
    CommandNotAllowed(String),

    // Validation
    #[error("Validation error: {0}")]
    ValidationError(String),
    #[error("Invalid package name: {0}")]
    InvalidPackageName(String),

    // Repository
    #[error("Repository not found: {0}")]
    RepoNotFound(String),
    #[error("Failed to parse repository: {0}")]
    RepoParseError(String),
    #[error("Package {0} not found in repository {1}")]
    PackageNotFoundInRepo(String, String),
    #[error("Repository already exists: {0}")]
    RepoAlreadyExists(String),

    // Download
    #[error("Download failed: {0}")]
    DownloadFailed(String),
    #[error("SHA256 verification failed for {0}")]
    VerificationFailed(String),
    #[error("File not found: {0}")]
    FileNotFound(PathBuf),

    // Build
    #[error("Build failed: {0}")]
    BuildFailed(String),
    #[error("makepkg failed: {0}")]
    MakepkgFailed(String),
    #[error("PKGBUILD generation failed: {0}")]
    PkgbuildGenerationFailed(String),

    // Database
    #[error("Database error: {0}")]
    DatabaseError(#[from] rusqlite::Error),

    // I/O
    #[error("IO error: {0}")]
    IoError(#[from] io::Error),

    // Parsing
    #[error("JSON parsing error: {0}")]
    JsonParseError(#[from] serde_json::Error),
    #[error("TOML parsing error: {0}")]
    TomlParseError(#[from] toml::de::Error),
    #[error("HTTP request error: {0}")]
    HttpError(#[from] reqwest::Error),
    #[error("XML parsing error: {0}")]
    XmlParseError(#[from] quick_xml::Error),

    // Other
    #[error("Command execution failed: {0}")]
    CommandFailed(String),
    #[error("Third party tool error: {0}\nOutput: {1}")]
    ThirdPartyToolError(String, String),
    #[error("Unknown error: {0}")]
    Unknown(String),
}
```

### Result Type

```rust
pub type Result<T> = std::result::Result<T, IiError>;
```

---

## CLI Types

### Cli

Main CLI argument parser.

**Location:** `src/cli/mod.rs`

```rust
#[derive(Parser, Debug)]
#[command(name = "ii")]
pub struct Cli {
    pub animation: Option<String>,
    pub demo: bool,
    pub process: String,
    pub name: Option<String>,
    pub verbose: bool,
    pub dry_run: bool,
    pub system: bool,
    pub user: bool,
    pub yes: bool,
    pub no_confirm: bool,
    pub cache_dir: Option<PathBuf>,
    pub no_auto_cleanup: bool,
    pub cache_threshold: Option<String>,
    pub theme: Option<String>,
    pub concurrent: usize,
    pub no_parallel: bool,
    pub slot: Option<String>,
    pub command: Commands,
}
```

### Commands

Available subcommands.

```rust
#[derive(Subcommand, Debug)]
pub enum Commands {
    Install { packages: Vec<String>, format: Option<String>, asset: Option<String>, prerelease: bool, version: Option<String>, arch: Option<String>, libc: Option<String> },
    Remove { packages: Vec<String>, all_slots: bool },
    Purge { packages: Vec<String> },
    Run { package: String, slot: Option<String> },
    Update { packages: Vec<String> },
    Refresh,
    Ri { packages: Vec<String> },
    History { limit: Option<usize>, package: Option<String>, operation: Option<String>, source: Option<String> },
    Cleanup { all: bool, expired: bool, downloads: bool, git: bool, repo: bool },
    Undo { id: Option<i64> },
    Redo { id: Option<i64> },
    Repo { action: RepoAction },
    Cross { action: CrossAction },
    Version,
    Build { path: PathBuf, install: bool },
    Search { package: String },
    Tar { action: TarAction },
    InternalWorker { task: WorkerTask },
    AppConfig { action: AppConfigAction },
}
```

### RepoAction

Repository management subcommands.

```rust
#[derive(Subcommand, Debug)]
pub enum RepoAction {
    Add { repo_type: RepoTypeArg, name: String, url: String, extra_args: Vec<String>, dist: Option<String>, component: Option<String>, key_url: Option<String>, no_key: bool, archive_type: Option<String>, install_path: Option<String> },
    List,
    Remove { name: String },
    Search { package: String },
    Sync,
    Status,
}
```

### CrossAction

Cross-distro subcommands.

```rust
#[derive(Subcommand, Debug)]
pub enum CrossAction {
    List { slots: bool, package: Option<String> },
    Refresh,
    Update,
    Install { packages: Vec<String> },
}
```

### RepoTypeArg

Repository type CLI argument.

```rust
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum RepoTypeArg {
    Deb,
    Rpm,
    Tarball,
}
```

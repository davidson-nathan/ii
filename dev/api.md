# API Documentation - ii v2.0

## Core Types

### Config

Main configuration manager for ii.

```rust
pub struct Config {
    pub root_dir: PathBuf,
    pub repos_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub keys_dir: PathBuf,
    pub db_path: PathBuf,
    pub log_path: PathBuf,
    pub build_root: PathBuf,
}

impl Config {
    pub fn new() -> Result<Self, IiError>
    pub fn new_in(path: &Path) -> Result<Self, IiError>
    pub fn ensure_directories(&self) -> Result<(), IiError>
    pub fn load_repo(&self, name: &str) -> Result<RepoConfig, IiError>
    pub fn list_repos(&self) -> Result<Vec<RepoConfig>, IiError>
    pub fn save_repo(&self, repo: &RepoConfig) -> Result<(), IiError>
    pub fn remove_repo(&self, name: &str) -> Result<(), IiError>
}
```

### RepoConfig

Repository configuration.

```rust
pub struct RepoConfig {
    pub name: String,
    pub repo_type: RepoType,
    pub url: String,
    pub enabled: bool,
}

impl RepoConfig {
    pub fn new(name: String, repo_type: RepoType, url: String) -> Self
}
```

### RepoType

Type of repository.

```rust
pub enum RepoType {
    Deb { dist: String, component: String },
    Rpm,
    Tarball { archive_type: String, install_path: String },
}
```

## Distribution Detection

### Distro

Detected Linux distribution.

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
    pub fn detect() -> Result<Self, IiError>
    pub fn package_manager(&self) -> PackageManager
}
```

### PackageManager

Available package managers.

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
}
```

## Package Manager Executor

### PackageManagerExecutor

Executes package manager commands with a fixed set of supported package managers.

**Supported Package Managers:**
- `apt` - Debian/Ubuntu
- `dnf` - Fedora/RHEL
- `pacman` - Arch Linux
- `zypper` - openSUSE
- `apk` - Alpine

```rust
pub struct PackageManagerExecutor {
    pm: PackageManager,
    sudo: bool,
}

impl PackageManagerExecutor {
    pub fn new() -> Result<Self, IiError>
    pub fn with_sudo(mut self) -> Self
    pub async fn install(&self, packages: &[String]) -> Result<(), IiError>
    pub async fn remove(&self, packages: &[String]) -> Result<(), IiError>
    pub async fn update(&self) -> Result<(), IiError>
    pub async fn refresh(&self) -> Result<(), IiError>
    pub async fn upgrade(&self) -> Result<(), IiError>
    pub async fn check_installed(&self, package: &str) -> Result<bool, IiError>
}
```

## History Database

### History

Tracks package operations.

```rust
pub struct History {
    db: Connection,
}

impl History {
    pub fn new(path: &Path) -> Result<Self, IiError>
    pub fn init(&self) -> Result<(), IiError>
    pub fn record(&self, action: Action, package: &str) -> Result<i64, IiError>
    pub fn record_install(&self, package: &str) -> Result<i64, IiError>
    pub fn record_remove(&self, package: &str) -> Result<i64, IiError>
    pub fn list(&self, limit: Option<usize>) -> Result<Vec<Operation>, IiError>
    pub fn get(&self, id: i64) -> Result<Operation, IiError>
    pub fn undo(&self, id: i64) -> Result<Operation, IiError>
}
```

### Action

Type of operation.

```rust
#[derive(Debug, Clone, Copy)]
pub enum Action {
    Install,
    Remove,
    InstallSys,
}
```

### Operation

Recorded operation.

```rust
#[derive(Debug)]
pub struct Operation {
    pub id: i64,
    pub action: Action,
    pub package: String,
    pub timestamp: DateTime<Utc>,
    pub is_system: bool,
}
```

## Repository Management

### RepoManager

Manages configured repositories.

```rust
pub struct RepoManager {
    config: Config,
}

impl RepoManager {
    pub fn new(config: Config) -> Self
    pub fn add(&self, repo: RepoConfig) -> Result<(), IiError>
    pub fn list(&self) -> Result<Vec<RepoConfig>, IiError>
    pub fn remove(&self, name: &str) -> Result<(), IiError>
    pub fn get(&self, name: &str) -> Result<RepoConfig, IiError>
    pub fn find_package(&self, package: &str) -> Result<(RepoConfig, PackageInfo), IiError>
    pub async fn search_repo(&self, repo: &RepoConfig, package: &str) -> Result<Option<PackageInfo>>
    pub async fn list_packages(&self, repo: &RepoConfig) -> Result<Vec<PackageInfo>>
    pub fn list_repos(&self) -> Result<Vec<RepoConfig>, IiError>
    pub fn enable(&self, name: &str) -> Result<(), IiError>
    pub fn disable(&self, name: &str) -> Result<(), IiError>
}
```

### PackageInfo

Information about a package from a repository.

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

## Package Builder

### PkgBuildGenerator

Generates PKGBUILD files.

```rust
pub struct PkgBuildGenerator;

impl PkgBuildGenerator {
    pub fn generate_deb_pkgbuild(
        pkg_name: &str,
        pkg_info: &PackageInfo,
        deb_path: &Path,
    ) -> Result<String>

    pub fn generate_rpm_pkgbuild(
        pkg_name: &str,
        pkg_info: &PackageInfo,
        rpm_path: &Path,
    ) -> Result<String>

    pub fn generate_tarball_pkgbuild(
        pkg_name: &str,
        pkg_info: &PackageInfo,
        tarball_path: &Path,
    ) -> Result<String>

    pub fn generate_from_source(
        pkg_name: &str,
        source_url: &str,
        version: &str,
    ) -> Result<String>

    pub fn generate_from_foreign(
        pkg_name: &str,
        version: &str,
        source_url: &str,
        pkg_path: &Path,
        repo: &RepoConfig,
    ) -> Result<String>
}
```

### MakepkgBuilder

Wrapper for makepkg.

```rust
pub struct MakepkgBuilder;

impl MakepkgBuilder {
    pub async fn build(
        pkgbuild_path: &Path,
        noconfirm: bool,
    ) -> Result<PathBuf>

    pub async fn build_and_install(
        pkgbuild_path: &Path,
        noconfirm: bool,
    ) -> Result<()>

    pub async fn install(
        package_path: &Path,
        noconfirm: bool,
    ) -> Result<()>

    fn find_built_package(dir: &Path) -> Result<PathBuf>
}
```

## Download & Verification

### Downloader

Handles HTTP downloads and verification.

```rust
pub struct Downloader {
    client: Client,
    progress_style: Option<ProgressStyle>,
}

impl Downloader {
    pub fn new() -> Self
    pub fn with_progress_style(style: ProgressStyle) -> Self
    pub async fn download(&self, url: &str, dest: &Path) -> Result<(), IiError>
    pub async fn download_with_progress(&self, url: &str, dest: &Path) -> Result<(), IiError>
    pub async fn verify_sha256(&self, file: &Path, expected: &str) -> Result<bool, IiError>
    pub async fn compute_sha256(&self, file: &Path) -> Result<String, IiError>
}
```

## Error Handling

### IiError

All possible errors in ii.

```rust
#[derive(Error, Debug)]
pub enum IiError {
    // Configuration errors
    #[error("Configuration not found at {0}")]
    ConfigNotFound(PathBuf),

    #[error("Failed to parse configuration: {0}")]
    ConfigParseError(String),

    #[error("Failed to save configuration: {0}")]
    ConfigSaveError(String),

    // Distribution detection errors
    #[error("Failed to detect Linux distribution")]
    DistroDetectionFailed,

    #[error("Unsupported distribution: {0}")]
    UnsupportedDistro(String),

    // Package manager errors
    #[error("Package manager not found for: {0}")]
    PackageManagerNotFound(String),

    #[error("Package operation failed: {0}")]
    PackageOperationFailed(String),

    #[error("Package {0} is not installed")]
    PackageNotInstalled(String),

    // Repository errors
    #[error("Repository not found: {0}")]
    RepoNotFound(String),

    #[error("Failed to parse repository: {0}")]
    RepoParseError(String),

    #[error("Package {0} not found in repository {1}")]
    PackageNotFoundInRepo(String, String),

    #[error("Repository already exists: {0}")]
    RepoAlreadyExists(String),

    // Download errors
    #[error("Download failed: {0}")]
    DownloadFailed(String),

    #[error("SHA256 verification failed for {0}")]
    VerificationFailed(String),

    #[error("File not found: {0}")]
    FileNotFound(PathBuf),

    // Build errors
    #[error("Build failed: {0}")]
    BuildFailed(String),

    #[error("makepkg failed: {0}")]
    MakepkgFailed(String),

    // Database errors
    #[error("Database error: {0}")]
    DatabaseError(#[from] rusqlite::Error),

    // IO errors
    #[error("IO error: {0}")]
    IoError(#[from] io::Error),
}
```

## Result Type

```rust
pub type Result<T> = std::result::Result<T, IiError>;
```

## CLI Types

### Cli

Main CLI structure.

```rust
#[derive(Parser, Debug)]
#[command(name = "ii")]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}
```

### Commands

Available commands.

```rust
#[derive(Subcommand, Debug)]
pub enum Commands {
    Install { packages: Vec<String> },
    Remove { packages: Vec<String> },
    Update,
    Refresh,
    Ri { packages: Vec<String> },
    History { limit: Option<usize> },
    Undo { id: i64 },
    Repo { action: RepoAction },
    Version,
    Build { path: PathBuf, install: bool },
    Search { package: String },
}
```

### RepoAction

Repository subcommands.

```rust
#[derive(Subcommand, Debug)]
pub enum RepoAction {
    Add {
        repo_type: RepoTypeArg,
        name: String,
        url: String,
        dist: Option<String>,
        component: Option<String>,
        archive_type: Option<String>,
        install_path: Option<String>,
    },
    List,
    Remove { name: String },
    Search { package: String },
}
```

# Rust Implementation Plan - ii v2.0 (Install It)

## Executive Summary

This document outlines the comprehensive plan to rewrite `ii` (Install It) in Rust, transforming it from a Bash-based universal package manager wrapper into a robust, type-safe, and performant application with enhanced features including foreign repository support and package building capabilities.

## Architecture Overview

### High-Level Architecture

```mermaid
graph TB
    CLI[CLI Parser] --> Core[Core Application]
    Core --> Distro[Distro Detection]
    Core --> PM[Package Manager Layer]
    Core --> History[History/Database]
    Core --> Repo[Repository Manager]
    Core --> Builder[Package Builder]
    
    Repo --> DEB[DEB Parser]
    Repo --> RPM[RPM Parser]
    Repo --> Tarball[Tarball Handler]
    
    Builder --> PKGBUILD[PKGBUILD Generator]
    Builder --> Makepkg[Makepkg Wrapper]
    
    Core --> Download[Download & Verify]
    Core --> Config[Config Manager]
```

### Project Structure

```
ii/
├── Cargo.toml                    # Project manifest
├── Cargo.lock                    # Dependency lock file
├── Makefile                      # Build system
├── src/
│   ├── main.rs                   # Entry point
│   ├── cli.rs                    # CLI argument parsing
│   ├── error.rs                  # Error types and handling
│   ├── config.rs                 # Configuration management
│   ├── distro.rs                 # Linux distribution detection
│   ├── package_manager.rs       # Package manager abstraction
│   ├── history.rs                # SQLite database operations
│   ├── repo/
│   │   ├── mod.rs                # Repository module
│   │   ├── manager.rs            # Repo add/list/remove
│   │   ├── deb.rs                # DEB repository parser
│   │   ├── rpm.rs                # RPM repository parser
│   │   └── tarball.rs            # Tarball source handler
│   ├── builder/
│   │   ├── mod.rs                # Builder module
│   │   ├── pkgbuild.rs           # PKGBUILD generator
│   │   └── makepkg.rs            # Makepkg wrapper
│   ├── download.rs               # HTTP download and SHA256 verification
│   └── utils.rs                  # Utility functions
├── tests/
│   ├── integration/              # Integration tests
│   └── unit/                     # Unit tests
├── docs/
│   ├── architecture.md           # Architecture documentation
│   └── api.md                    # API documentation
└── README.md                     # Updated README
```

## Core Modules

### 1. Error Handling (`error.rs`)

**Purpose**: Centralized error handling with detailed error types

**Design**:
```rust
pub enum IiError {
    // Configuration errors
    ConfigNotFound(PathBuf),
    ConfigParseError(String),
    
    // Distribution detection errors
    DistroDetectionFailed,
    UnsupportedDistro(String),
    
    // Package manager errors
    PackageManagerNotFound(String),
    PackageOperationFailed(String),
    
    // Repository errors
    RepoNotFound(String),
    RepoParseError(String),
    MetadataDownloadFailed(String),
    PackageNotFoundInRepo(String, String),
    
    // Download errors
    DownloadFailed(String),
    VerificationFailed(String),
    
    // Build errors
    BuildFailed(String),
    MakepkgFailed(String),
    
    // Database errors
    DatabaseError(rusqlite::Error),
    
    // IO errors
    IoError(io::Error),
}
```

**Dependencies**: `thiserror`, `anyhow`

### 2. Configuration Management (`config.rs`)

**Purpose**: Manage `~/.config/ii/` configuration and repository definitions

**Design**:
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
    pub fn new() -> Result<Self, IiError>;
    pub fn ensure_directories(&self) -> Result<(), IiError>;
    pub fn load_repo(&self, name: &str) -> Result<RepoConfig, IiError>;
    pub fn list_repos(&self) -> Result<Vec<RepoConfig>, IiError>;
    pub fn save_repo(&self, repo: &RepoConfig) -> Result<(), IiError>;
    pub fn remove_repo(&self, name: &str) -> Result<(), IiError>;
}

pub enum RepoType {
    Deb { dist: String, component: String },
    Rpm,
    Tarball { archive_type: String, install_path: String },
}

pub struct RepoConfig {
    pub name: String,
    pub repo_type: RepoType,
    pub url: String,
}
```

**Dependencies**: `dirs`, `serde`, `toml`

### 3. Distribution Detection (`distro.rs`)

**Purpose**: Detect Linux distribution and select appropriate package manager

**Design**:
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageManager {
    Apt,
    Dnf,
    Pacman,
    Zypper,
    Apk,
}

impl Distro {
    pub fn detect() -> Result<Self, IiError>;
    pub fn package_manager(&self) -> PackageManager;
}

impl PackageManager {
    pub fn install_command(&self, packages: &[&str]) -> Vec<String>;
    pub fn remove_command(&self, packages: &[&str]) -> Vec<String>;
    pub fn update_command(&self) -> Vec<String>;
    pub fn refresh_command(&self) -> Vec<String>;
}
```

**Dependencies**: `regex`

### 4. Package Manager Abstraction (`package_manager.rs`)

**Purpose**: Execute package manager commands with proper error handling

**Design**:
```rust
pub struct PackageManagerExecutor {
    pm: PackageManager,
    sudo: bool,
}

impl PackageManagerExecutor {
    pub fn new(pm: PackageManager) -> Self;
    pub fn with_sudo(mut self) -> Self;
    
    pub fn install(&self, packages: &[String]) -> Result<(), IiError>;
    pub fn remove(&self, packages: &[String]) -> Result<(), IiError>;
    pub fn update(&self) -> Result<(), IiError>;
    pub fn refresh(&self) -> Result<(), IiError>;
    
    pub fn check_installed(&self, package: &str) -> Result<bool, IiError>;
}
```

**Dependencies**: `tokio`, `command-group`

### 5. History/Database (`history.rs`)

**Purpose**: Track all package operations with SQLite

**Design**:
```rust
pub struct History {
    db: Connection,
}

#[derive(Debug)]
pub struct Operation {
    pub id: i64,
    pub action: Action,
    pub package: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy)]
pub enum Action {
    Install,
    Remove,
    InstallSys,
}

impl History {
    pub fn new(path: &Path) -> Result<Self, IiError>;
    pub fn init(&self) -> Result<(), IiError>;
    
    pub fn record(&self, action: Action, package: &str) -> Result<i64, IiError>;
    pub fn list(&self, limit: Option<usize>) -> Result<Vec<Operation>, IiError>;
    pub fn get(&self, id: i64) -> Result<Operation, IiError>;
    pub fn undo(&self, id: i64) -> Result<Operation, IiError>;
}
```

**Dependencies**: `rusqlite`, `chrono`

### 6. Repository Management (`repo/`)

#### 6.1 Repository Manager (`repo/manager.rs`)

**Purpose**: Add, list, and remove repositories

**Design**:
```rust
pub struct RepoManager {
    config: Config,
}

impl RepoManager {
    pub fn new(config: Config) -> Self;
    
    pub fn add(&self, repo: RepoConfig) -> Result<(), IiError>;
    pub fn list(&self) -> Result<Vec<RepoConfig>, IiError>;
    pub fn remove(&self, name: &str) -> Result<(), IiError>;
    pub fn get(&self, name: &str) -> Result<RepoConfig, IiError>;
    
    pub fn find_package(&self, package: &str) -> Result<(RepoConfig, PackageInfo), IiError>;
}
```

#### 6.2 DEB Parser (`repo/deb.rs`)

**Purpose**: Parse Debian repository metadata (Packages.gz)

**Design**:
```rust
pub struct DebParser;

pub struct PackageInfo {
    pub name: String,
    pub version: String,
    pub filename: String,
    pub sha256: String,
    pub url: String,
}

impl DebParser {
    pub fn parse_repo(repo: &RepoConfig, package: &str) -> Result<PackageInfo, IiError>;
    
    fn fetch_metadata(repo: &RepoConfig) -> Result<String, IiError>;
    fn parse_packages(content: &str, target: &str) -> Result<PackageInfo, IiError>;
}
```

**Dependencies**: `reqwest`, `flate2`

#### 6.3 RPM Parser (`repo/rpm.rs`)

**Purpose**: Parse RPM repository metadata (repodata/primary.xml.gz)

**Design**:
```rust
pub struct RpmParser;

pub struct PackageInfo {
    pub name: String,
    pub version: String,
    pub filename: String,
    pub url: String,
}

impl RpmParser {
    pub fn parse_repo(repo: &RepoConfig, package: &str) -> Result<PackageInfo, IiError>;
    
    fn fetch_metadata(repo: &RepoConfig) -> Result<String, IiError>;
    fn parse_primary_xml(content: &str, target: &str) -> Result<PackageInfo, IiError>;
}
```

**Dependencies**: `reqwest`, `flate2`, `quick-xml`

#### 6.4 Tarball Handler (`repo/tarball.rs`)

**Purpose**: Handle tarball sources with version checking

**Design**:
```rust
pub struct TarballHandler;

pub struct PackageInfo {
    pub name: String,
    pub version: String,
    pub url: String,
    pub install_path: String,
}

impl TarballHandler {
    pub fn get_package_info(repo: &RepoConfig) -> Result<PackageInfo, IiError>;
    
    fn check_version(&self, url: &str, strategy: VersionStrategy) -> Result<String, IiError>;
}

pub enum VersionStrategy {
    Headers,
    Scraping,
}
```

**Dependencies**: `reqwest`, `scraper`

### 7. Package Builder (`builder/`)

#### 7.1 PKGBUILD Generator (`builder/pkgbuild.rs`)

**Purpose**: Generate PKGBUILD files for Arch packages

**Design**:
```rust
pub struct PkgBuildGenerator;

pub struct PkgBuildOptions {
    pub pkgname: String,
    pub pkgver: String,
    pub pkgrel: u32,
    pub pkgdesc: String,
    pub arch: Vec<String>,
    pub url: String,
    pub license: Vec<String>,
    pub options: Vec<String>,
    pub source: Vec<String>,
    pub sha256sums: Vec<String>,
    pub provides: Vec<String>,
    pub conflicts: Vec<String>,
    pub depends: Vec<String>,
}

impl PkgBuildGenerator {
    pub fn generate_deb_pkgbuild(
        pkg_name: &str,
        pkg_info: &PackageInfo,
        deb_path: &Path,
    ) -> Result<String, IiError>;
    
    pub fn generate_rpm_pkgbuild(
        pkg_name: &str,
        pkg_info: &PackageInfo,
        rpm_path: &Path,
    ) -> Result<String, IiError>;
    
    pub fn generate_tarball_pkgbuild(
        pkg_name: &str,
        pkg_info: &PackageInfo,
        tarball_path: &Path,
    ) -> Result<String, IiError>;
}
```

#### 7.2 Makepkg Wrapper (`builder/makepkg.rs`)

**Purpose**: Execute makepkg with proper error handling

**Design**:
```rust
pub struct MakepkgBuilder;

impl MakepkgBuilder {
    pub fn build_and_install(
        pkgbuild_path: &Path,
        noconfirm: bool,
    ) -> Result<(), IiError>;
    
    pub fn build(
        pkgbuild_path: &Path,
        noconfirm: bool,
    ) -> Result<PathBuf, IiError>;
    
    pub fn install(package_path: &Path, noconfirm: bool) -> Result<(), IiError>;
}
```

**Dependencies**: `tokio`, `command-group`

### 8. Download & Verification (`download.rs`)

**Purpose**: Download files with progress and SHA256 verification

**Design**:
```rust
pub struct Downloader;

impl Downloader {
    pub fn download_with_progress(
        url: &str,
        dest: &Path,
    ) -> Result<(), IiError>;
    
    pub fn download(url: &str, dest: &Path) -> Result<(), IiError>;
    
    pub fn verify_sha256(file: &Path, expected: &str) -> Result<bool, IiError>;
    
    pub fn compute_sha256(file: &Path) -> Result<String, IiError>;
}
```

**Dependencies**: `reqwest`, `sha2`, `indicatif`

### 9. CLI Parser (`cli.rs`)

**Purpose**: Parse command-line arguments

**Design**:
```rust
#[derive(Parser, Debug)]
#[command(name = "ii")]
#[command(about = "Install It - Universal Package Manager", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Install one or more packages
    Install {
        packages: Vec<String>,
    },
    
    /// Remove one or more packages
    Remove {
        packages: Vec<String>,
    },
    
    /// Update all packages
    Update,
    
    /// Refresh package manager cache
    Refresh,
    
    /// Refresh and install
    Ri {
        packages: Vec<String>,
    },
    
    /// Show operation history
    History {
        #[arg(short, long)]
        limit: Option<usize>,
    },
    
    /// Undo an operation
    Undo {
        id: i64,
    },
    
    /// Repository management
    Repo {
        #[command(subcommand)]
        action: RepoAction,
    },
    
    /// Show version information
    Version,
}

#[derive(Subcommand, Debug)]
pub enum RepoAction {
    /// Add a repository
    Add {
        #[arg(value_enum)]
        repo_type: RepoTypeArg,
        name: String,
        url: String,
        
        #[arg(short, long)]
        dist: Option<String>,
        
        #[arg(short, long)]
        component: Option<String>,
        
        #[arg(long)]
        archive_type: Option<String>,
        
        #[arg(long)]
        install_path: Option<String>,
    },
    
    /// List repositories
    List,
    
    /// Remove a repository
    Remove {
        name: String,
    },
}

#[derive(ValueEnum, Clone, Debug)]
pub enum RepoTypeArg {
    Deb,
    Rpm,
    Tarball,
}
```

**Dependencies**: `clap`

### 10. Main Application (`main.rs`)

**Purpose**: Orchestrate all modules and handle commands

**Design**:
```rust
#[tokio::main]
async fn main() -> Result<(), IiError> {
    let cli = Cli::parse();
    
    let config = Config::new()?;
    config.ensure_directories()?;
    
    let history = History::new(&config.db_path)?;
    history.init()?;
    
    match cli.command {
        Commands::Install { packages } => {
            cmd_install(config, history, packages).await?;
        }
        Commands::Remove { packages } => {
            cmd_remove(config, history, packages).await?;
        }
        Commands::Update => {
            cmd_update(config, history).await?;
        }
        Commands::Refresh => {
            cmd_refresh(config).await?;
        }
        Commands::Ri { packages } => {
            cmd_refresh(config).await?;
            cmd_install(config, history, packages).await?;
        }
        Commands::History { limit } => {
            cmd_history(history, limit)?;
        }
        Commands::Undo { id } => {
            cmd_undo(config, history, id).await?;
        }
        Commands::Repo { action } => {
            cmd_repo(config, action).await?;
        }
        Commands::Version => {
            cmd_version();
        }
    }
    
    Ok(())
}
```

## Dependencies

### Core Dependencies

```toml
[dependencies]
# CLI
clap = { version = "4.5", features = ["derive"] }

# Async runtime
tokio = { version = "1.35", features = ["full"] }

# Error handling
thiserror = "1.0"
anyhow = "1.0"

# Serialization
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
toml = "0.8"

# Database
rusqlite = { version = "0.30", features = ["bundled"] }

# HTTP client
reqwest = { version = "0.11", features = ["gzip", "json"] }

# Compression
flate2 = "1.0"

# XML parsing
quick-xml = "0.31"

# HTML scraping
scraper = "0.18"

# Cryptography
sha2 = "0.10"

# Progress bars
indicatif = "0.17"

# File system
dirs = "5.0"

# Command execution
command-group = "5.0"

# Date/time
chrono = "0.4"

# Logging
tracing = "0.1"
tracing-subscriber = "0.3"

# Regex
regex = "1.10"
```

### Dev Dependencies

```toml
[dev-dependencies]
tempfile = "3.8"
assert_cmd = "2.0"
predicates = "3.0"
```

## Implementation Phases

### Phase 1: Foundation (Core Infrastructure)

1. **Project Setup**
   - Initialize Cargo project
   - Set up directory structure
   - Configure dependencies
   - Create Makefile

2. **Error Handling**
   - Implement `IiError` enum
   - Add `thiserror` derives
   - Create error conversion traits

3. **Configuration**
   - Implement `Config` struct
   - Add directory creation
   - Implement repo config loading/saving

4. **Distribution Detection**
   - Implement `Distro` enum
   - Add `/etc/os-release` parsing
   - Implement package manager mapping

### Phase 2: Legacy Features (Bash Compatibility)

5. **Package Manager Layer**
   - Implement `PackageManagerExecutor`
   - Add command generation
   - Implement execution with sudo

6. **History/Database**
   - Implement `History` struct
   - Add SQLite schema
   - Implement CRUD operations

7. **CLI Parser**
   - Implement `Cli` struct with `clap`
   - Add all subcommands
   - Add argument validation

8. **Main Application**
   - Implement command handlers
   - Add async orchestration
   - Add error handling

### Phase 3: Repository Management

9. **Repository Manager**
   - Implement `RepoManager`
   - Add repo add/list/remove
   - Add package search

10. **DEB Parser**
    - Implement metadata fetching
    - Add Packages.gz parsing
    - Add package info extraction

11. **RPM Parser**
    - Implement metadata fetching
    - Add primary.xml.gz parsing
    - Add package info extraction

12. **Tarball Handler**
    - Implement version checking
    - Add header scraping
    - Add package info generation

### Phase 4: Package Building

13. **PKGBUILD Generator**
    - Implement DEB PKGBUILD template
    - Implement RPM PKGBUILD template
    - Implement tarball PKGBUILD template

14. **Makepkg Wrapper**
    - Implement build execution
    - Add install execution
    - Add error handling

15. **Download & Verification**
    - Implement HTTP download
    - Add progress bars
    - Add SHA256 verification

### Phase 5: Integration & Polish

16. **Command Integration**
    - Integrate repo management
    - Integrate package building
    - Add update logic

17. **Logging**
    - Add structured logging
    - Configure log levels
    - Add file logging

18. **Testing**
    - Write unit tests
    - Write integration tests
    - Add test coverage

19. **Documentation**
    - Update README
    - Add architecture docs
    - Add usage examples

20. **Build System**
    - Create Makefile
    - Add build targets
    - Add install target

## Testing Strategy

### Unit Tests

- **Error handling**: Test all error variants
- **Configuration**: Test config loading/saving
- **Distro detection**: Test parsing logic
- **Package manager**: Test command generation
- **History**: Test database operations
- **Repo parsers**: Test metadata parsing
- **PKGBUILD generator**: Test template generation

### Integration Tests

- **Install command**: Test package installation
- **Remove command**: Test package removal
- **Update command**: Test system update
- **Repo management**: Test repo add/list/remove
- **Package building**: Test full build pipeline

### Test Utilities

```rust
// tests/common/mod.rs
pub fn setup_test_config() -> Config;
pub fn setup_test_history() -> History;
pub fn create_test_repo(name: &str) -> RepoConfig;
pub fn cleanup_test_files();
```

## Build System

### Makefile Targets

```makefile
.PHONY: all build clean install test lint fmt check

all: build

build:
	cargo build --release

clean:
	cargo clean

install: build
	install -Dm755 target/release/ii $(DESTDIR)/usr/local/bin/ii

test:
	cargo test

lint:
	cargo clippy -- -D warnings

fmt:
	cargo fmt -- --check

check: fmt lint test
```

## Migration Strategy

### From Bash to Rust

1. **Parallel Development**: Keep Bash version functional during development
2. **Feature Parity**: Ensure all Bash features work in Rust
3. **Gradual Rollout**: Test Rust version in staging before production
4. **Backward Compatibility**: Maintain same CLI interface

### Configuration Migration

1. **Auto-migration**: Detect old Bash config and migrate
2. **Format Compatibility**: Support both old and new formats
3. **Validation**: Validate migrated configs

## Performance Considerations

1. **Async I/O**: Use `tokio` for concurrent operations
2. **Caching**: Cache repository metadata locally
3. **Lazy Loading**: Load configs on-demand
4. **Connection Pooling**: Reuse HTTP connections
5. **Parallel Downloads**: Download multiple packages concurrently

## Security Considerations

1. **SHA256 Verification**: Verify all downloads
2. **GPG Keys**: Future support for repository signing
3. **Sudo Handling**: Proper privilege escalation
4. **Input Validation**: Sanitize all user inputs
5. **Path Traversal**: Prevent directory traversal attacks

## Future Enhancements

1. **TUI**: Add text-based user interface
2. **Flatpak/Snap**: Add support for containerized packages
3. **GitHub Integration**: Install from GitHub repositories
4. **Plugin System**: Allow custom package sources
5. **Rollback**: Enhanced rollback with system package managers
6. **Search**: Package search across all repos
7. **Dependencies**: Automatic dependency resolution
8. **Conflicts**: Conflict detection and resolution

## Success Criteria

- [ ] All Bash features implemented in Rust
- [ ] DEB/RPM/Tarball repository support working
- [ ] Package building functional on Arch Linux
- [ ] History tracking and undo working
- [ ] Comprehensive test coverage (>80%)
- [ ] Documentation complete
- [ ] Performance comparable or better than Bash
- [ ] Zero security vulnerabilities

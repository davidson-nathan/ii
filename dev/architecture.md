# Architecture Documentation - ii v2.0

## Overview

ii (Install It) is a universal package manager written in Rust that provides a unified interface for package management across different Linux distributions. The architecture is designed to be modular, type-safe, and extensible.

## High-Level Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        CLI Parser (clap)                        │
└─────────────────────────────────────────────────────────────────┘
                                 │
                                 ▼
┌─────────────────────────────────────────────────────────────────┐
│                      Core Application Layer                     │
│  ┌──────────┐  ┌────────────┐  ┌──────────┐  ┌──────────────┐   │
│  │  Config  │  │  Distro    │  │  History │  │  PackageMgr  │   │
│  │ Manager  │  │  Detection │  │  Database│  │  Executor    │   │
│  └──────────┘  └────────────┘  └──────────┘  └──────────────┘   │
└─────────────────────────────────────────────────────────────────┘
                                 │
                                 ▼
┌─────────────────────────────────────────────────────────────────┐
│                     Repository Management                       │
│  ┌─────────────┐  ┌─────────┐  ┌─────────┐  ┌──────────────┐   │
│  │   Repo      │  │  DEB    │  │  RPM    │  │  Tarball     │   │
│  │   Manager   │  │  Parser │  │  Parser │  │  Handler     │   │
│  └─────────────┘  └─────────┘  └─────────┘  └──────────────┘   │
└─────────────────────────────────────────────────────────────────┘
                                 │
                                 ▼
┌─────────────────────────────────────────────────────────────────┐
│                      Package Builder                            │
│  ┌──────────────┐  ┌────────────────────────────────────────┐   │
│  │ PKGBUILD     │  │  Makepkg Wrapper                       │   │
│  │ Generator    │  │  - build()                             │   │
│  │              │  │  - build_and_install()                 │   │
│  └──────────────┘  └────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────────┘
                                 │
                                 ▼
┌─────────────────────────────────────────────────────────────────┐
│                      Download & Verify                          │
│  ┌──────────────┐  ┌────────────────────────────────────────┐   │
│  │  Downloader  │  │  SHA256 Verification                   │   │
│  └──────────────┘  └────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────────┘
```

## Module Descriptions

### 1. CLI Parser (`cli.rs`)

The CLI module uses `clap` for argument parsing. It defines all available commands and subcommands.

**Main Commands:**
- `install` - Install packages
- `remove` - Remove packages
- `update` - Update all packages
- `refresh` - Refresh package cache
- `ri` - Refresh and install
- `history` - Show operation history
- `undo` - Undo an operation
- `repo` - Repository management
- `build` - Build from PKGBUILD
- `search` - Search packages
- `version` - Show version

### 2. Configuration Management (`config.rs`)

The config module manages all configuration including:
- Directory paths (config, cache, keys, build)
- Repository configurations
- User preferences

**Key Types:**
- `Config` - Main configuration struct
- `RepoConfig` - Repository configuration
- `RepoType` - Repository type enum (Deb, Rpm, Tarball)

### 3. Distribution Detection (`distro.rs`)

Detects the current Linux distribution and maps it to the appropriate package manager.

**Supported Distributions:**
- Debian/Ubuntu variants → apt
- Fedora/RHEL variants → dnf
- Arch Linux variants → pacman
- openSUSE → zypper
- Alpine → apk

### 4. Package Manager Executor (`package_manager.rs`)

Abstraction layer for executing package manager commands. Provides:
- Async command execution
- Sudo elevation
- Command construction for each PM type
- Installation status checking

### 5. History Database (`history.rs`)

SQLite-based operation history with:
- Operation recording (install, remove, install-sys)
- Operation listing with limits
- Operation undo functionality

**Schema:**
```sql
CREATE TABLE operations (
    id INTEGER PRIMARY KEY,
    action TEXT NOT NULL,
    package TEXT NOT NULL,
    timestamp DATETIME NOT NULL,
    is_system BOOLEAN DEFAULT 0
);
```

### 6. Repository Management (`repo/`)

#### Repo Manager (`manager.rs`)
- Add/list/remove repositories
- Search packages across repos
- Enable/disable repositories

#### DEB Parser (`deb.rs`)
- Parse Debian repository metadata (Packages.gz)
- Extract package information (name, version, sha256, url)

#### RPM Parser (`rpm.rs`)
- Parse RPM repository metadata (primary.xml.gz)
- Extract package information from XML

#### Tarball Handler (`tarball.rs`)
- Handle tarball sources
- Version checking strategies (headers, scraping)

### 7. Package Builder (`builder/`)

#### PKGBUILD Generator (`pkgbuild.rs`)
- Generate PKGBUILDs from:
  - DEB packages
  - RPM packages
  - Tarball sources
  - Foreign packages

#### Makepkg Wrapper (`makepkg.rs`)
- Execute makepkg commands
- Find built packages
- Install built packages

### 8. Download & Verification (`download.rs`)
- HTTP downloads with progress
- SHA256 verification
- Retry logic

### 9. Error Handling (`error.rs`)

Centralized error enum with:
- Configuration errors
- Distribution detection errors
- Package manager errors
- Repository errors
- Download/verification errors
- Build errors
- Database errors

## Data Flow

### Installing a Package

```
1. User runs: ii install package_name
2. CLI parses arguments
3. Check if package is already installed
4. Try native package manager install
5. If not found:
   a. Detect distribution
   b. If Arch Linux:
      i. Search configured repositories
      ii. Download package
      iii. Generate PKGBUILD
      iv. Run makepkg
      v. Install built package
6. Record operation in history
7. Log result
```

### Adding a Repository

```
1. User runs: ii repo add type name url [options]
2. Validate inputs
3. Create RepoConfig
4. Save to repos directory
5. Log the addition
```

### Undo Operation

```
1. User runs: ii undo id
2. Load operation from database
3. Determine inverse action:
   - Install → Remove
   - Remove → Install
   - InstallSys → Remove
4. Execute inverse action
5. Update history
6. Log result
```

## Error Handling Strategy

- All errors are wrapped in `IiError` enum
- Errors are logged with tracing
- User-friendly error messages
- Proper exit codes (0 for success, 1 for errors)

## Logging

Uses `tracing` crate with:
- Console output with colors
- File output to log path
- Multiple log levels (debug, info, warn, error)

## Concurrency Model

- Async/await throughout
- Tokio runtime for async operations
- Parallel repository searches
- Non-blocking downloads

## Security Considerations

- Input sanitization for all user inputs
- Path traversal prevention
- SHA256 verification for downloads
- Sudo command execution with proper handling

## Performance

- Lazy config loading
- Repository metadata caching (future)
- HTTP connection pooling (future)
- Parallel package downloads (future)

# Architecture

## Overview

ii is structured around a modular architecture with clear separation of concerns. The codebase is organized into distinct layers: CLI interface, application logic, backend execution, core services, and infrastructure utilities.

## Directory Structure

```
ii/
├── src/
│   ├── main.rs                  # Entry point
│   ├── lib.rs                   # Library root and public exports
│   ├── config.rs                # Configuration management (user/system modes)
│   ├── security.rs              # Security validation and privilege management
│   ├── sandbox.rs               # Sandboxed execution for untrusted operations
│   ├── traits.rs                # Shared trait definitions (CommandExecutor, etc.)
│   ├── validation.rs            # Input validation (package names, URLs, paths)
│   ├── worker/                  # Privilege-dropping worker subprocess
│   │
│   ├── cli/                     # Command-line interface layer
│   │   ├── mod.rs               # Argument parser (clap derive)
│   │   ├── output.rs            # Themed output and formatting
│   │   ├── prompts.rs           # Interactive user prompts
│   │   ├── theme.rs             # Color theme definitions
│   │   ├── commands/            # Command handlers (install, remove, repo, etc.)
│   │   └── render/              # Progress bars and spinners
│   │
│   ├── app/                     # Application logic and workflows
│   │   ├── mod.rs               # App state management
│   │   ├── workflow.rs          # Package operation orchestrator
│   │   ├── cross_install.rs     # Cross-distro package installation
│   │   ├── cross_install/       # Cross-install backends (DEB, RPM, tarball, git, AppImage)
│   │   ├── tar_install/         # Tarball-specific installation logic
│   │   ├── git_update/          # Git release update handling
│   │   ├── undo/                # Undo/redo operation handlers
│   │   ├── slots.rs             # Slot-aware version management
│   │   ├── conflict.rs          # Package conflict detection
│   │   ├── refresher.rs         # Cross-repo metadata refresher
│   │   ├── updater.rs           # Cross-repo package updater
│   │   ├── resolver.rs          # Package source resolution
│   │   ├── cleanup.rs           # Cache cleanup operations
│   │   └── output/              # Output formatting and capture
│   │
│   ├── backends/                # Package manager backends
│   │   ├── native/              # CLI-based execution (production backend)
│   │   │   ├── mod.rs           # PackageManagerExecutor
│   │   │   ├── detect.rs        # Distribution and package manager detection
│   │   │   └── output_capture.rs # CLI output parsing (experimental feature)
│   │   ├── libs/                # Native library bindings (experimental)
│   │   │   ├── alpm/            # libalpm FFI bindings (Arch Linux)
│   │   │   ├── dpkg/            # libdpkg FFI bindings (Debian/Ubuntu)
│   │   │   ├── rpm/             # librpm FFI bindings (Fedora/openSUSE)
│   │   │   └── flatpak/         # libflatpak FFI bindings
│   │   ├── cross/               # Cross-distro repository handling
│   │   │   ├── manager.rs       # Repository manager
│   │   │   ├── deb/             # DEB repository parsing and installation
│   │   │   ├── rpm/             # RPM repository parsing and installation
│   │   │   └── tarball/         # Tarball repository handling
│   │   └── flatpak/             # Flatpak query and install operations
│   │
│   ├── core/                    # Core services and data layer
│   │   ├── errors.rs            # Centralized error types (IiError)
│   │   ├── history.rs           # SQLite-based operation history with undo
│   │   ├── cache.rs             # Cache management with configurable policies
│   │   ├── transaction.rs       # Transaction step execution
│   │   ├── transaction_manager.rs # Transaction orchestration
│   │   ├── snapshot_manager.rs  # System snapshot creation and restoration
│   │   ├── schema.rs            # Database schema definitions
│   │   ├── events.rs            # Event system for cross-module communication
│   │   ├── source.rs            # Package source identification
│   │   ├── tar_manifest.rs      # Tarball manifest tracking
│   │   ├── native_tracker.rs    # Native package tracking
│   │   ├── repository_service.rs # Repository CRUD operations
│   │   ├── error_ext.rs         # Error handling extensions
│   │   ├── models/              # Data models
│   │   │   ├── package.rs       # Package type and install mode
│   │   │   ├── install_mode.rs  # Install context (user/system)
│   │   │   └── app_config.rs    # App customization model
│   │   └── dal/                 # Data Access Layer
│   │       ├── mod.rs           # DAL coordinator
│   │       ├── repository.rs    # Repository data access
│   │       ├── key.rs           # GPG key data access
│   │       ├── models.rs        # DAL-specific models
│   │       ├── sync.rs          # Config-database synchronization
│   │       └── utils.rs         # Query utilities
│   │
│   ├── builder/                 # Package building (Arch Linux)
│   │   ├── pkgbuild.rs          # PKGBUILD generation
│   │   └── makepkg.rs           # makepkg integration
│   │
│   └── infra/                   # Infrastructure utilities
│       ├── download.rs          # HTTP download with progress and verification
│       ├── gpg.rs               # GPG key management
│       ├── archive.rs           # Archive extraction (tar, deb, rpm)
│       ├── command.rs           # Command execution abstraction
│       ├── loading_animations.rs # Loading animation types
│       ├── rate_limit.rs        # API rate limiting
│       ├── path.rs              # Path expansion and utilities
│       ├── temp.rs              # Temporary directory management
│       └── progress/            # Progress display components
│           ├── download_bar.rs  # Download progress bar
│           ├── spinner.rs       # Spinner component
│           ├── multi_bar.rs     # Multi-progress bar
│           ├── formatter.rs     # Progress formatting
│           └── stage_tracker.rs # Stage-based progress tracking
```

## Key Components

### Backend Architecture

ii uses a **CLI-based backend** as the default and only production-ready execution path. Native library bindings exist in the codebase but are experimental and not yet integrated.

| Backend | Status | Description |
|---------|--------|-------------|
| CLI (native/) | Production | Executes package manager commands as external processes |
| libalpm (libs/alpm/) | Experimental | FFI bindings for Arch Linux |
| libdpkg (libs/dpkg/) | Experimental | FFI bindings for Debian/Ubuntu |
| librpm (libs/rpm/) | Experimental | FFI bindings for Fedora/openSUSE |
| libflatpak (libs/flatpak/) | Experimental | FFI bindings for Flatpak |

The `PackageManagerExecutor` in `src/backends/native/mod.rs` detects the distribution at runtime and routes operations to the appropriate package manager command.

### Distribution Detection

The `src/backends/native/detect.rs` module provides:

- **`Distro::detect()`** — Identifies the Linux distribution by parsing `/etc/os-release`
- **`Distro::package_manager()`** — Maps detected distribution to its package manager
- **`Distro::detect_simple()`** — Fallback detection returning the `ID` field

Supported package managers: apt (Debian/Ubuntu), dnf (Fedora/RHEL), pacman (Arch), zypper (openSUSE), apk (Alpine).

### Cross-Distribution Installation

The `src/app/cross_install/` module handles installing packages from foreign formats:

- **DEB packages** — Parsed, downloaded, and converted via PKGBUILD on Arch
- **RPM packages** — Parsed, downloaded, and converted via PKGBUILD on Arch
- **Tarball packages** — Direct download and extraction with manifest tracking
- **Git releases** — Asset selection from GitHub/GitLab release APIs
- **AppImage packages** — Download, permission setup, and desktop integration

### Repository Management

The `src/backends/cross/` and `src/core/dal/` modules handle:

- Repository configuration parsing (TOML-based `.conf` files)
- Package metadata fetching and caching
- GPG key management and verification
- Config-database synchronization and drift detection

### History and Undo

The `src/core/history.rs` module provides SQLite-based operation tracking:

- Every operation (install, remove, update) is recorded with metadata
- Transactions support undo and redo via recorded state changes
- System snapshots enable point-in-time restoration

### Application Workflow

The `src/app/workflow.rs` module serves as the central orchestrator:

1. **Package resolution** — Determines package type (native, cross-distro, git, tarball, AppImage)
2. **Conflict detection** — Checks for existing installations and slot conflicts
3. **Transaction execution** — Coordinates backend operations with database tracking
4. **Post-install hooks** — Runs user-configured scripts and desktop integration

## Configuration

ii supports two operation modes:

| Mode | Config Directory | Data Directory | Access |
|------|------------------|----------------|--------|
| **System-wide** | `/etc/ii/` | `/var/lib/ii/` | Requires root/sudo |
| **User-local** | `~/.config/ii/` | `~/.local/share/ii/` | No sudo required |

Mode is selected automatically based on effective user ID, or explicitly via `--system`/`--user` flags.

## Feature Flags

| Feature | Default | Description |
|---------|---------|-------------|
| `backend` | No | Enables all native library bindings (alpm, dpkg, rpm, flatpak) |
| `alpm` | No | libalpm FFI bindings (Arch Linux) |
| `dpkg` | No | libdpkg FFI bindings (Debian/Ubuntu) |
| `rpm` | No | librpm FFI bindings (Fedora/openSUSE) |
| `flatpak` | No | libflatpak FFI bindings |
| `output-capture` | No | Structured CLI output parsing |

See [Backend Status](backend-status.md) for details on feature flag usage and current integration status.

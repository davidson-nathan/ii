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
│   │   ├── mod.rs               # Module exports, AppState, initialization
│   │   ├── common/              # Package-agnostic shared utilities
│   │   │   ├── mod.rs
│   │   │   ├── cleanup.rs       # Auto-cleanup logic
│   │   │   ├── conflict.rs      # Conflict detection
│   │   │   ├── refresher.rs     # Repository refresh
│   │   │   ├── resolver.rs      # Package resolution
│   │   │   ├── slots.rs         # Slot management
│   │   │   └── updater.rs       # Update checking
│   │   ├── native/              # Native package manager (apt/pacman/dnf/zypper)
│   │   │   ├── mod.rs
│   │   │   ├── types.rs         # NativeInstallOptions, NativeInstallResult
│   │   │   ├── install.rs       # Native installation
│   │   │   ├── remove.rs        # Native removal
│   │   │   ├── repos.rs         # Repo management (distro-specific)
│   │   │   ├── undo.rs          # Native undo handler
│   │   │   └── output.rs        # Native output formatting
│   │   ├── cross/               # Cross-distro packages (DEB/RPM/Tarball/Zst)
│   │   │   ├── mod.rs
│   │   │   ├── types.rs         # PackageFormat, DirectInstallOptions
│   │   │   ├── install.rs       # Cross installation + smart routing
│   │   │   ├── remove.rs        # Cross removal
│   │   │   ├── repos.rs         # Cross-distro repo management
│   │   │   ├── undo.rs          # Cross undo handler
│   │   │   ├── output.rs        # Cross output formatting
│   │   │   ├── helpers.rs       # Shared helper functions
│   │   │   ├── tarball.rs       # Tarball installation logic
│   │   │   └── backends/        # Backend-specific implementations
│   │   │       ├── mod.rs
│   │   │       └── arch.rs      # Arch/ALPM backend
│   │   ├── git/                 # Git release packages (GitHub/GitLab)
│   │   │   ├── mod.rs
│   │   │   ├── types.rs         # GitInstallOptions, AssetFormat, UpdateChecker
│   │   │   ├── releases.rs      # Release detection and asset selection
│   │   │   ├── install.rs       # Git release installation
│   │   │   ├── remove.rs        # Git release removal
│   │   │   ├── update.rs        # Git release update
│   │   │   ├── undo.rs          # Git undo handler
│   │   │   └── output.rs        # Git output formatting
│   │   ├── appimage/            # AppImage packages
│   │   │   ├── mod.rs
│   │   │   ├── types.rs         # AppImage types
│   │   │   ├── install.rs       # AppImage installation
│   │   │   ├── remove.rs        # AppImage removal
│   │   │   ├── undo.rs          # AppImage undo handler
│   │   │   └── output.rs        # AppImage output formatting
│   │   ├── flatpak/             # Flatpak packages
│   │   │   ├── mod.rs
│   │   │   ├── types.rs         # Flatpak types
│   │   │   ├── install.rs       # Flatpak installation
│   │   │   ├── remove.rs        # Flatpak removal
│   │   │   ├── undo.rs          # Flatpak undo handler
│   │   │   └── output.rs        # Flatpak output formatting
│   │   ├── tar/                 # Tarball packages (universal)
│   │   │   ├── mod.rs
│   │   │   ├── types.rs         # Tar types
│   │   │   ├── installer.rs     # TarInstaller
│   │   │   ├── downloader.rs    # TarDownloader
│   │   │   ├── verifier.rs      # TarVerifier
│   │   │   ├── undo.rs          # Tar undo handler
│   │   │   └── output.rs        # Tar output formatting
│   │   ├── workflow/            # CLI workflow orchestration
│   │   │   ├── mod.rs           # Shared helpers + re-exports
│   │   │   ├── install.rs       # Install workflow
│   │   │   ├── remove.rs        # Remove/purge workflow
│   │   │   ├── update.rs        # Update workflow
│   │   │   └── refresh.rs       # Refresh workflow
│   │   ├── output/              # Shared output formatters (search, refresh, etc.)
│   │   │   ├── mod.rs
│   │   │   ├── capture.rs       # Output capture
│   │   │   ├── refresh.rs       # Refresh output
│   │   │   ├── remove.rs        # Remove output
│   │   │   ├── search.rs        # Search output
│   │   │   └── update.rs        # Update output
│   │   └── undo/                # Shared undo dispatcher
│   │       └── mod.rs           # Routes to package-specific undo handlers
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

## Key Design Principles

### Self-Contained Package Modules

Each package type (native, cross, git, appimage, flatpak, tar) in `src/app/` is a self-contained module containing:
- `types.rs` - Package-specific types and options
- `install.rs` - Installation logic
- `remove.rs` - Removal logic
- `undo.rs` - Package-specific undo handler
- `output.rs` - Package-specific output formatting

This modular design ensures clear separation of concerns and makes each package type independently maintainable.

### Smart Routing

Cross-install automatically detects when a package format is native-compatible with the current system:

| System | Package | Behavior |
|--------|---------|----------|
| Arch (pacman) | `.zst` | Installs natively via pacman |
| Debian (apt) | `.deb` | Installs natively via dpkg |
| Fedora (dnf) | `.rpm` | Installs natively via dnf |
| Debian (apt) | `.rpm` | Converts and installs via cross-install |
| Arch (pacman) | `.deb` | Converts and installs via cross-install |

This intelligent routing ensures optimal performance by leveraging native package managers when possible.

### Repo Management Separation

Repository management respects each distribution's philosophy:

| Distro | Strategy | Details |
|--------|----------|---------|
| Arch/Manjaro | Read-only | Official repos only, use AUR for user packages |
| Debian/Ubuntu | Apt Wrapper | Uses `add-apt-repository` |
| Fedora/RHEL | DNF Wrapper | Uses `dnf config-manager` |
| openSUSE | Zypper Wrapper | Uses `zypper` |
| Cross-distro | Full ii management | Managed in `~/.config/ii/repos.d/` |

### Workflow Orchestration

The `src/app/workflow/` module provides high-level orchestration:
- CLI commands call `crate::app::workflow::*` functions
- Workflow delegates to appropriate package modules
- Each package module handles its own implementation details

## Import Path Reference

| Purpose | Import Path |
|---------|-------------|
| Install workflow | `crate::app::workflow::install` |
| Remove workflow | `crate::app::workflow::remove` |
| Update workflow | `crate::app::workflow::update` |
| Refresh workflow | `crate::app::workflow::refresh` |
| Native packages | `crate::app::native::*` |
| Cross-distro packages | `crate::app::cross::*` |
| Git releases | `crate::app::git::*` |
| AppImage packages | `crate::app::appimage::*` |
| Flatpak packages | `crate::app::flatpak::*` |
| Tarball packages | `crate::app::tar::*` |
| Slot management | `crate::app::common::slots` |
| Auto-cleanup | `crate::app::common::cleanup` |
| Security/privilege | `crate::security::Security` |
| Sandbox execution | `crate::sandbox::Sandbox` |
| Worker processes | `crate::worker::Worker` |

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

The `src/app/cross/` module handles installing packages from foreign formats:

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

The `src/app/workflow/` module serves as the central orchestrator:

1. **Package resolution** — Determines package type (native, cross-distro, git, tarball, AppImage)
2. **Conflict detection** — Checks for existing installations and slot conflicts
3. **Transaction execution** — Coordinates backend operations with database tracking
4. **Post-install hooks** — Runs user-configured scripts and desktop integration

## Privilege Separation Model

### Overview

The application uses a **privilege separation** model to minimize the risk of security vulnerabilities. When running with elevated privileges (root/sudo), operations are split between:

1. **Controller Process** (root): Manages resources and spawns workers
2. **Worker Processes** (unprivileged): Execute high-risk operations (downloads, extraction)
3. **Sandboxed Operations** (dropped privileges): Build operations in restricted environments

### Privilege Detection

The application detects its privilege level using:

- **Effective User ID**: `libc::geteuid() == 0` indicates root
- **SUDO_USER Environment Variable**: Original user who invoked sudo
- **Auto-Detection**: System mode if root, user mode if not root

```rust
// src/security.rs
if Security::is_root() {
    // Running as root - need to drop privileges for unsafe operations
    let user = Security::get_sudo_user().unwrap_or("nobody");
} else {
    // Running as normal user - safe to proceed directly
}
```

### Privilege Dropping Strategies

#### 1. Worker Processes

When running as root, high-risk operations delegate to worker processes:

```rust
// src/backends/cli/executor.rs
if Security::is_root() {
    // Download as unprivileged user
    Worker::spawn_download(url, target, sha256, &config.worker_user, temp_dir)?;
} else {
    // Run directly
    downloader.download(url, target).await?;
}
```

The worker process:
1. Is spawned using `runuser -u <user>` to drop privileges
2. Verifies it's NOT running as root before executing (`Security::verify_not_root()`)
3. Fails with a security error if the check fails

#### 2. Sandboxed Builds

Build operations use sandboxing with privilege dropping:

```rust
// src/builder/makepkg.rs
let sandbox = Sandbox::new("makepkg")
    .uid(uid)
    .gid(gid)
    .current_dir(build_dir);
```

The sandbox uses (in order of preference):
- **bwrap** (primary): `bwrap --uid <uid> --gid <gid>` — full namespace isolation
- **setpriv** (fallback for unshare/direct): `setpriv --reuid <uid> --regid <gid>`
- **Secure failure**: If no tool is available, the operation fails rather than running as root

#### 3. Directory Ownership

When root creates directories for unprivileged users:

```rust
Security::fix_dir_ownership(temp_dir, "username")?;
```

This uses `chown -R` to recursively change ownership, with optimizations:
- Skips if not running as root (no permissions to chown)
- Skips if directory doesn't exist yet
- Skips if already owned by target user

### Security Guarantees

1. **Verification**: Workers actively verify they're not running as root
2. **Fail-Secure**: If privilege dropping fails, the operation aborts
3. **Tool Availability**: Required tools (runuser, chown) are checked before use
4. **Clear Errors**: Privilege failures provide actionable error messages

### Configuration

The privilege model is configured via:

- `--system`: Force system-wide mode (requires root)
- `--user`: Force user-local mode (no sudo required)
- Auto-detection: System mode if root, otherwise user mode

### Worker User

By default, worker processes run as the `nobody` user (configurable via `worker_user` in config). When using sudo, the `SUDO_USER` is preferred to maintain file ownership.

### Security Checklist

- [x] Never run downloads as root (workers verify with `verify_not_root()`)
- [x] Never run archive extraction as root (workers verify with `verify_not_root()`)
- [x] Always verify privilege dropping succeeded (sandbox fails securely)
- [x] Always check tool availability before using (`verify_tools_available()`)
- [x] Provide clear error messages for privilege failures
- [x] Sandbox privilege dropping fails securely when tools unavailable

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

## Backend naming: CLI default vs native FFI

The **default** package-manager backend is `src/backends/cli`, which shells out to distro tools. `src/backends/native` is a **compatibility facade** that re-exports the CLI executor and owns distro detection. Optional FFI backends under `src/backends/libs` (`alpm`, `dpkg`, `rpm`, `flatpak` features) bind to native libraries and are opt-in. Do not rename these modules without a compatibility plan.

Last reviewed: 2026-07-17

# ii Architecture

## Module Structure

The `src/app/` layer is organized into self-contained package modules, a shared utilities module, and a workflow orchestration layer.

```
src/app/
├── mod.rs              # Module exports, AppState, initialization
├── common/             # Package-agnostic shared utilities
│   ├── mod.rs
│   ├── cleanup.rs      # Auto-cleanup logic
│   ├── conflict.rs     # Conflict detection
│   ├── refresher.rs    # Repository refresh
│   ├── resolver.rs     # Package resolution
│   ├── slots.rs        # Slot management
│   └── updater.rs      # Update checking
├── native/             # Native package manager (apt/pacman/dnf/zypper)
│   ├── mod.rs
│   ├── types.rs        # NativeInstallOptions, NativeInstallResult
│   ├── install.rs      # Native installation
│   ├── remove.rs       # Native removal
│   ├── repos.rs        # Repo management (distro-specific)
│   ├── undo.rs         # Native undo handler
│   └── output.rs       # Native output formatting
├── cross/              # Cross-distro packages (DEB/RPM/Tarball/Zst)
│   ├── mod.rs
│   ├── types.rs        # PackageFormat, DirectInstallOptions
│   ├── install.rs      # Cross installation + smart routing
│   ├── remove.rs       # Cross removal
│   ├── repos.rs        # Cross-distro repo management
│   ├── undo.rs         # Cross undo handler
│   ├── output.rs       # Cross output formatting
│   ├── helpers.rs      # Shared helper functions
│   ├── tarball.rs      # Tarball installation logic
│   └── backends/       # Backend-specific implementations
│       ├── mod.rs
│       └── arch.rs     # Arch/ALPM backend
├── git/                # Git release packages (GitHub/GitLab)
│   ├── mod.rs
│   ├── types.rs        # GitInstallOptions, AssetFormat, UpdateChecker
│   ├── releases.rs     # Release detection and asset selection
│   ├── install.rs      # Git release installation
│   ├── remove.rs       # Git release removal
│   ├── update.rs       # Git release update
│   ├── undo.rs         # Git undo handler
│   └── output.rs       # Git output formatting
├── appimage/           # AppImage packages
│   ├── mod.rs
│   ├── types.rs        # AppImage types
│   ├── install.rs      # AppImage installation
│   ├── remove.rs       # AppImage removal
│   ├── undo.rs         # AppImage undo handler
│   └── output.rs       # AppImage output formatting
├── flatpak/            # Flatpak packages
│   ├── mod.rs
│   ├── types.rs        # Flatpak types
│   ├── install.rs      # Flatpak installation
│   ├── remove.rs       # Flatpak removal
│   ├── undo.rs         # Flatpak undo handler
│   └── output.rs       # Flatpak output formatting
├── tar/                # Tarball packages (universal)
│   ├── mod.rs
│   ├── types.rs        # Tar types
│   ├── installer.rs    # TarInstaller
│   ├── downloader.rs   # TarDownloader
│   ├── verifier.rs     # TarVerifier
│   ├── undo.rs         # Tar undo handler
│   └── output.rs       # Tar output formatting
├── workflow/           # CLI workflow orchestration
│   ├── mod.rs          # Shared helpers + re-exports
│   ├── install.rs      # Install workflow
│   ├── remove.rs       # Remove/purge workflow
│   ├── update.rs       # Update workflow
│   └── refresh.rs      # Refresh workflow
├── output/             # Shared output formatters (search, refresh, etc.)
│   ├── mod.rs
│   ├── capture.rs      # Output capture
│   ├── refresh.rs      # Refresh output
│   ├── remove.rs       # Remove output
│   ├── search.rs       # Search output
│   └── update.rs       # Update output
└── undo/               # Shared undo dispatcher
    └── mod.rs          # Routes to package-specific undo handlers
```

## Key Design Principles

### 1. Self-Contained Package Modules

Each package type (native, cross, git, appimage, flatpak, tar) has its own module containing:
- `types.rs` - Package-specific types and options
- `install.rs` - Installation logic
- `remove.rs` - Removal logic
- `undo.rs` - Package-specific undo handler
- `output.rs` - Package-specific output formatting

### 2. Smart Routing

Cross-install automatically detects when a package format is native-compatible with the current system:

| System | Package | Behavior |
|--------|---------|----------|
| Arch (pacman) | `.zst` | Installs natively via pacman |
| Debian (apt) | `.deb` | Installs natively via dpkg |
| Fedora (dnf) | `.rpm` | Installs natively via dnf |
| Debian (apt) | `.rpm` | Converts and installs via cross-install |
| Arch (pacman) | `.deb` | Converts and installs via cross-install |

### 3. Repo Management Separation

Repository management respects each distribution's philosophy:

| Distro | Strategy | Details |
|--------|----------|---------|
| Arch/Manjaro | Read-only | Official repos only, use AUR for user packages |
| Debian/Ubuntu | Apt Wrapper | Uses `add-apt-repository` |
| Fedora/RHEL | DNF Wrapper | Uses `dnf config-manager` |
| openSUSE | Zypper Wrapper | Uses `zypper` |
| Cross-distro | Full ii management | Managed in `~/.config/ii/repos.d/` |

### 4. Workflow Orchestration

The `workflow/` module provides high-level orchestration:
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

# Changelog

## [Unreleased] - 2025-04-20

### Architecture Refactoring

Major refactoring of the `src/app/` module structure to organize code by package type, making each module self-contained.

#### New Module Structure

- **`app/native/`** - Native package manager operations (apt/pacman/dnf/zypper)
- **`app/cross/`** - Cross-distro package operations (DEB/RPM/Tarball/Zst)
- **`app/git/`** - Git release package operations (GitHub/GitLab)
- **`app/appimage/`** - AppImage package operations
- **`app/flatpak/`** - Flatpak package operations
- **`app/tar/`** - Tarball package operations
- **`app/common/`** - Package-agnostic shared utilities (slots, cleanup, conflict resolution)
- **`app/workflow/`** - CLI workflow orchestration (install, remove, update, refresh)

#### Self-Contained Package Modules

Each package module now contains:
- `types.rs` - Package-specific types and options
- `install.rs` - Installation logic
- `remove.rs` - Removal logic
- `undo.rs` - Package-specific undo handler
- `output.rs` - Package-specific output formatting

### New Features

#### .zst Package Support

- Added `PackageFormat::Zst` to cross-install types
- Added `AssetFormat::TarZst` to git release asset detection
- Full support for zstandard-compressed packages from Arch Linux repositories

#### Smart Routing for Native-Compatible Packages

Cross-install now detects when a package format matches the native package manager:

| System | Package | Behavior |
|--------|---------|----------|
| Arch | `.zst` | Installs via pacman natively |
| Debian/Ubuntu | `.deb` | Installs via dpkg natively |
| Fedora/RHEL | `.rpm` | Installs via dnf natively |

Incompatible formats (e.g., `.rpm` on Debian) still use cross-install conversion.

#### Repo Management Separation

Clear separation between native and cross-distro repository management:

- **Arch/Manjaro**: Official repos only (read-only). No add/remove operations.
- **Debian/Ubuntu**: Uses `add-apt-repository` for native repo management.
- **Fedora/RHEL**: Uses `dnf config-manager` for native repo management.
- **openSUSE**: Uses `zypper` for native repo management.
- **Cross-distro**: Fully managed by ii in `~/.config/ii/repos.d/`.

Added `RepoManagement` enum with 5 strategies: `ArchOfficialOnly`, `AptWrapper`, `DnfWrapper`, `ZypperWrapper`, `CrossDistroManaged`.

### Workflow Split

Split the monolithic `workflow.rs` (1,460 lines) into a directory structure:

- `app/workflow/mod.rs` - Shared helpers and re-exports
- `app/workflow/install.rs` - Install workflow orchestration
- `app/workflow/remove.rs` - Remove/purge workflow
- `app/workflow/update.rs` - Update workflow (including self-update)
- `app/workflow/refresh.rs` - Refresh workflow

### Deleted Files

- `src/app/cross_install.rs` (4,373 lines) - Moved to `app/cross/`
- `src/app/tar_install/` (entire directory) - Moved to `app/tar/`
- `src/app/git_update/` (entire directory) - Moved to `app/git/`

### Import Path Changes

| Old Path | New Path |
|----------|----------|
| `crate::app::cross_install` | `crate::app::cross` |
| `crate::app::cross_install::git` | `crate::app::git` |
| `crate::app::cross_install::appimage` | `crate::app::appimage` |
| `crate::app::git_update` | `crate::app::git::update` |
| `crate::app::tar_install` | `crate::app::tar` |
| `crate::app::slots` | `crate::app::common::slots` |
| `crate::app::cleanup` | `crate::app::common::cleanup` |

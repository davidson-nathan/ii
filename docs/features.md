# Features

**Install It**: A unified package management interface for Linux.

---

## Overview

Install It provides a single, consistent interface for managing packages across multiple Linux distributions. It bridges the gap between native package managers and cross-distribution installation workflows, enabling users to install packages from any source on any supported distribution.

---

## Status Legend

| Status | Description |
|--------|-------------|
| **Implemented** | Fully functional, tested, with rollback support |
| **Partial** | Core functionality works; some features pending |
| **Scaffold** | Architecture in place; implementation pending |
| **Planned** | Documented and scheduled for development |
| **De-scoped** | Removed from current release scope |

---

## Native Package Management

Install packages using the system's native package manager with full lifecycle support.

| Feature | Status | Module | Notes |
|---------|--------|--------|-------|
| Arch Linux (pacman) | Implemented | `src/backends/native/` | Full lifecycle: install, remove, update, search |
| Debian/Ubuntu (apt) | Implemented | `src/backends/native/` | Full lifecycle support |
| Fedora/RHEL (dnf) | Implemented | `src/backends/native/` | Full lifecycle support |
| openSUSE (zypper) | Implemented | `src/backends/native/` | Full lifecycle support |
| Alpine (apk) | Partial | `src/backends/native/` | Basic install/remove; limited cross-repo |
| Package search | Partial | `src/backends/libs/alpm/` | Exact match supported; fuzzy search de-scoped |
| Repository management | Implemented | `src/core/dal/repository` | Full CRUD operations |
| GPG key management | Implemented | `src/core/dal/key` | Auto-detection and verification |
| Package cache | Implemented | `src/core/cache.rs` | Configurable TTL and cleanup |

---

## Cross-Distribution Installation

Install packages from foreign package formats on any supported distribution.

| Feature | Status | Module | Notes |
|---------|--------|--------|-------|
| Tarball installation | Implemented | `src/backends/cross/tarball` | Full lifecycle with slot support |
| DEB installation | Implemented | `src/backends/cross/deb` | Native on Debian/Ubuntu; conversion via debtap/alien on others |
| RPM installation | Implemented | `src/backends/cross/rpm` | Native on Fedora/RHEL/openSUSE; conversion via debtap/alien on others |
| GitHub releases | Implemented | `src/app/cross_install/git` | Direct installation from release assets |
| Git release slots (tar) | Implemented | `src/app/cross_install/git` | Version slots for tarball assets |
| Cross-repo refresh | Implemented | `src/cli/commands/cross` | Rate-limited metadata updates |
| Cross-repo list | Implemented | `src/cli/commands/cross` | Status and version tracking |
| Cross-repo update | Implemented | `src/cli/commands/cross` | Batch update workflow |

### Cross-Installation Matrix

| Target Distro | DEB Source | RPM Source | Tarball |
|---------------|------------|------------|---------|
| Arch/Manjaro | debtap conversion | debtap conversion | Direct |
| Debian/Ubuntu | Direct | alien conversion | Direct |
| Fedora/RHEL | alien conversion | Direct | Direct |
| openSUSE | alien conversion | Direct (zypper) | Direct |

---

## AppImage Support

Manage AppImage packages with tracked metadata and desktop integration.

| Feature | Status | Module | Notes |
|---------|--------|--------|-------|
| AppImage install | Implemented | `src/app/cross_install/appimage` | Download, install, desktop entry |
| AppImage remove | Implemented | `src/app/cross_install/appimage` | Cleanup with history tracking |
| AppImage slots | Implemented | `src/app/cross_install/appimage` | Named slots (stable, nightly, etc.) |
| AppImage launcher | Implemented | `src/app/cross_install/appimage` | PATH symlink management |
| AppImage desktop entry | Implemented | `src/app/cross_install/appimage` | XDG-compliant integration |

---

## Flatpak Support

Full Flatpak lifecycle management with Flathub integration.

| Feature | Status | Module | Notes |
|---------|--------|--------|-------|
| Flatpak install | Implemented | `src/backends/flatpak/` | Full lifecycle |
| Flatpak remove | Implemented | `src/backends/flatpak/` | Desktop entry cleanup |
| Flatpak search | Implemented | `src/backends/flatpak/` | Flathub repository search |
| Flatpak update | Implemented | `src/backends/flatpak/` | Batch update workflow |

---

## Application Customization

Customize installed applications with hooks, desktop entries, and naming.

| Feature | Status | Module | Notes |
|---------|--------|--------|-------|
| Custom application name | Implemented | `src/app/cross_install/` | Tarball, DEB, RPM support |
| Custom desktop entry | Implemented | `src/backends/cross/mod.rs` | XDG-compliant |
| Pre-install hooks | Implemented | `src/app/cross_install/` | Execute before installation |
| Post-install hooks | Implemented | `src/backends/cross/mod.rs` | Execute after installation |
| App configuration CLI | Implemented | `src/cli/commands/app_config` | Full CRUD interface |
| Chrome sandbox fix | Planned | N/A | Pending implementation |

---

## Transaction & Rollback

Atomic operations with full undo capability.

| Feature | Status | Module | Notes |
|---------|--------|--------|-------|
| Install transaction | Implemented | `src/core/transaction.rs` | Atomic DB + filesystem |
| Remove transaction | Implemented | `src/core/transaction.rs` | Atomic cleanup |
| History recording | Implemented | `src/core/history.rs` | Full audit trail |
| Undo operation | Implemented | `src/app/undo/` | Per-source handlers |
| Redo operation | Implemented | `src/cli/commands/redo` | Reverse undo |

### Undo Support by Source

| Source | Status | Notes |
|--------|--------|-------|
| Native packages | Implemented | Package manager reverses |
| Tarball | Implemented | File cleanup |
| Git releases | Implemented | Asset cleanup |
| AppImage | Implemented | Symlink + desktop cleanup |
| Flatpak | Implemented | Flatpak uninstall |

---

## Command-Line Interface

| Feature | Status | Module | Notes |
|---------|--------|--------|-------|
| `install` | Implemented | `src/cli/commands/install` | Prefix parsing (deb:, tar:, rpm:, git:) |
| `remove` | Implemented | `src/cli/commands/remove` | Slot-aware removal |
| `update` | Implemented | `src/cli/commands/update` | Native package updates |
| `refresh` | Implemented | `src/cli/commands/refresh` | Cache refresh |
| `search` | Implemented | `src/cli/commands/search` | Multi-repository search |
| `history` | Implemented | `src/cli/commands/history` | Filterable operation log |
| `undo` / `redo` | Implemented | `src/cli/commands/` | Transaction reversal |
| `build` | Implemented | `src/cli/commands/build` | PKGBUILD wrapper |
| `version` | Implemented | `src/cli/commands/version` | Build information |
| Theme system | Implemented | `src/cli/theme.rs` | Configurable colors |
| Progress rendering | Implemented | `src/cli/render/progress` | Spinners, progress bars |
| Table rendering | Implemented | `src/cli/render/table` | Formatted output |

---

## Backend Architecture

Install It supports pluggable backends for package manager interaction.

| Backend | Type | Status | Notes |
|---------|------|--------|-------|
| CLI Backend | Default | Implemented | Shell execution; universal compatibility |
| ALPM Backend | Native | Implemented | Direct libalpm bindings (Arch) |
| DPKG Backend | Native | Implemented | Direct libdpkg bindings (Debian) |
| RPM Backend | Native | Implemented | Direct librpm bindings (Fedora) |
| Flatpak Backend | Native | Implemented | Direct libflatpak bindings |

**Performance**: Native backends provide 1.5-2x performance improvement over CLI backend when enabled.

---

## Data Model

| Entity | Status | Notes |
|--------|--------|-------|
| Package records | Implemented | SQLite with foreign key constraints |
| Repository records | Implemented | Database as source of truth |
| GPG key metadata | Implemented | DB + filesystem synchronization |
| Slot management | Implemented | Per-package version slots |
| History audit | Implemented | Action + details JSON |
| App configuration | Implemented | Custom name, desktop, hooks |

---

## De-scoped Features

The following features were removed from the current release scope:

- Snap package support
- TUI (Terminal User Interface) mode
- Interactive package selection
- Dependency graph resolver
- Fuzzy package search
- Automated security update mode
- Scheduler integration (systemd/cron)
- Build templates (CMake, Autotools, Meson)
- Dependency visualization
- Docker/Podman integration hooks

These may be reconsidered for future releases based on user demand and resource availability.

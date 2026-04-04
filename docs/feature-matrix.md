# Feature Matrix

Canonical feature status for ii v2.0. Last updated: 2026-04-04.

## Status Legend

| Status      | Description                                                         |
| ----------- | ------------------------------------------------------------------- |
| `Implemented` | Fully functional, tested, with rollback support                    |
| `Partial`    | Core works, some features missing                                  |
| `Scaffold`   | Skeleton code present, not functional                              |
| `Planned`     | Documented but not started                                         |
| `De-scoped`   | Explicitly removed from current delivery scope                     |

---

## Native Package Management

| Feature                      | Status        | Module                     | Notes                               |
| ---------------------------- | ------------- | --------------------------- | ----------------------------------- |
| Arch pacman                  | Implemented   | `src/backends/native/`     | Full lifecycle support             |
| Package search               | Partial       | `src/backends/libs/alpm/`  | Exact/native search works; fuzzy/pattern matching is de-scoped for v2 |
| Repository management        | Implemented   | `src/core/dal/repository`  | Full CRUD                          |
| GPG key management           | Implemented   | `src/core/dal/key`         | Auto-detection                     |
| Package cache                | Implemented   | `src/core/cache.rs`        | Cleanup supported                  |

---

## Cross-Distro Installation

| Feature                      | Status        | Module                     | Notes                               |
| ---------------------------- | ------------- | --------------------------- | ----------------------------------- |
| Tarball install              | Implemented   | `src/backends/cross/tarball` | Full lifecycle + slots            |
| DEB install                  | Implemented   | `src/backends/cross/deb`   | Native install on Debian/Ubuntu, debtap on Arch, alien on others |
| RPM install                  | Implemented   | `src/backends/cross/rpm`   | Native install on Fedora/RHEL/OpenSUSE, debtap on Arch, alien on others |
| GitHub releases              | Implemented   | `src/app/cross_install/git` | tar.gz/xz/bz2/rpm/deb/appimage   |
| Git releases (slots: tar*)   | Implemented   | `src/app/cross_install/git` | Supported for tar.gz/xz/bz2 assets |
| Git releases (slots: deb/rpm/appimage) | De-scoped   | -                          | Additional slot parity removed from v2 scope |
| Cross-repo refresh           | Implemented   | `src/cli/commands/cross`   | Rate limited (1 req/2s/domain)    |
| Cross-repo list              | Implemented   | `src/cli/commands/cross`   | Status display                     |
| Cross-repo update            | Implemented   | `src/cli/commands/cross`   | Batch update                       |

---

## App Customization

| Feature                      | Status        | Module                     | Notes                               |
| ---------------------------- | ------------- | --------------------------- | ----------------------------------- |
| Custom name (tarball)        | Implemented   | `src/app/cross_install/`   | Full support                        |
| Custom desktop (tarball)     | Implemented   | `src/app/cross_install/`   | Full support                        |
| Custom name (DEB/RPM)        | Implemented   | `src/backends/cross/mod.rs` | Desktop entry modification         |
| Custom desktop (DEB/RPM)     | Implemented   | `src/backends/cross/mod.rs` | Copy to share/applications         |
| Post-install hook (tarball)  | Implemented   | `src/app/cross_install/`   | Full support                        |
| Post-install hook (DEB/RPM)  | Implemented   | `src/backends/cross/mod.rs` | Executed after native install      |
| Pre-install hook (tarball)   | Implemented   | `src/app/cross_install/`   | Full support                        |
| Pre-install hook (DEB/RPM)   | Implemented   | `src/backends/cross/mod.rs` | Executed before native install     |
| App config CRUD              | Implemented   | `src/cli/commands/app_config` | CLI interface                      |
| Chrome-sandbox fix           | Planned       | -                          | Not implemented yet                 |

---

## Flatpak Support

| Feature                      | Status        | Module                     | Notes                               |
| ---------------------------- | ------------- | --------------------------- | ----------------------------------- |
| Flatpak install             | Implemented   | `src/backends/flatpak/`    | Full lifecycle                     |
| Flatpak remove              | Implemented   | `src/backends/flatpak/`    | Cleanup desktop entries            |
| Flatpak search              | Implemented   | `src/backends/flatpak/`    | Flathub integration                |
| Flatpak update              | Implemented   | `src/backends/flatpak/`    | Batch update                       |

---

## Snap Support

| Feature                      | Status        | Module                     | Notes                               |
| ---------------------------- | ------------- | --------------------------- | ----------------------------------- |
| Snap install/remove/update   | De-scoped     | -                          | Removed from v2 delivery scope      |
| Snap repository management   | De-scoped     | -                          | Removed from v2 delivery scope      |

---

## AppImage Support

| Feature                      | Status        | Module                     | Notes                               |
| ---------------------------- | ------------- | --------------------------- | ----------------------------------- |
| AppImage install             | Implemented   | `src/app/cross_install/appimage` | Download + install + desktop     |
| AppImage remove              | Implemented   | `src/app/cross_install/appimage` | Cleanup + history                |
| AppImage slots               | Implemented   | `src/app/cross_install/appimage` | Named slots (e.g., --slot nightly)|
| AppImage launcher            | Implemented   | `src/app/cross_install/appimage` | Symlink in PATH                  |
| AppImage desktop entry      | Implemented   | `src/app/cross_install/appimage` | XDG compliant                    |

---

## Transaction & Rollback

| Feature                      | Status        | Module                     | Notes                               |
| ---------------------------- | ------------- | --------------------------- | ----------------------------------- |
| Install transaction          | Implemented   | `src/core/transaction.rs`  | Atomic DB + filesystem changes     |
| Remove transaction           | Implemented   | `src/core/transaction.rs`  | Atomic                             |
| History recording            | Implemented   | `src/core/history.rs`      | Full audit trail                   |
| Undo operation               | Implemented   | `src/app/undo/`            | Per-source undo handlers           |
| Undo (native)                | Implemented   | `src/app/undo/native.rs`   | Pacman reverses                    |
| Undo (tarball)               | Implemented   | `src/app/undo/tarball.rs`  | File cleanup                       |
| Undo (git)                   | Implemented   | `src/app/undo/git.rs`      | Git release cleanup                |
| Undo (appimage)              | Implemented   | `src/app/undo/appimage.rs` | Symlink + desktop cleanup          |
| Undo (flatpak)               | Implemented   | `src/app/undo/flatpak.rs`  | Flatpak uninstall                  |
| Update undo/redo (cross/git/appimage/flatpak update actions) | De-scoped | `src/app/undo/` | Update reversal parity removed from v2 scope |
| Snapshot/backup              | De-scoped     | `src/core/snapshot_manager.rs` | Snapshot manager exists but full pre-update backup workflow is de-scoped |

---

## CLI & UX

| Feature                      | Status        | Module                     | Notes                               |
| ---------------------------- | ------------- | --------------------------- | ----------------------------------- |
| Install command              | Implemented   | `src/cli/commands/install` | Prefix parsing (deb:, tar:, etc.)  |
| Remove command               | Implemented   | `src/cli/commands/remove`  | Slot-aware                          |
| Update command               | Implemented   | `src/cli/commands/update`  | Native packages                     |
| Refresh command              | Implemented   | `src/cli/commands/refresh` | Cache refresh                       |
| Search command               | Implemented   | `src/cli/commands/search`  | Multi-repo                          |
| History command             | Implemented   | `src/cli/commands/history` | Filtering by source                |
| Redo command                 | Implemented   | `src/cli/commands/redo`    | Reverse undo                        |
| Build (PKGBUILD)            | Implemented   | `src/cli/commands/build`   | makepkg wrapper                    |
| Version command             | Implemented   | `src/cli/commands/version` | Build info                          |
| Theme/colors                 | Implemented   | `src/cli/theme.rs`         | Configurable                        |
| Progress rendering           | Implemented   | `src/cli/render/progress` | Spinners + progress bars           |
| Table rendering              | Implemented   | `src/cli/render/table`    | Repository lists                    |
| TUI mode                     | De-scoped     | -                          | Removed from v2 delivery scope      |
| Interactive selection       | De-scoped     | -                          | Removed from v2 delivery scope      |

---

## Backend Expansion

| Feature                      | Status        | Notes                                           |
| ---------------------------- | ------------- | ----------------------------------------------- |
| Debian/Ubuntu cross-backend  | Implemented   | Direct DEB support on Debian/Ubuntu + debtap/alien conversion on others |
| Fedora/RHEL cross-backend    | Implemented   | Direct RPM support on Fedora/RHEL + debtap/alien conversion on others |
| openSUSE cross-backend       | Implemented   | Direct RPM + zypper support                   |
| Alpine cross-backend         | Partial       | APK support via apk add; limited cross-repo support |
| Gentoo native backend        | De-scoped     | Removed from v2 delivery scope                                 |
| Void Linux native backend    | De-scoped     | Removed from v2 delivery scope                                    |
| Slackware native backend     | De-scoped     | Removed from v2 delivery scope                        |
| BSD native backend           | De-scoped     | Removed from v2 delivery scope                     |

---

## Advanced Workflow Features

| Feature                      | Status        | Notes                                           |
| ---------------------------- | ------------- | ----------------------------------------------- |
| Conflict detection (slot/block policy) | Implemented | `src/app/conflict.rs`, `src/app/slots.rs` |
| Dependency graph resolver    | De-scoped     | Removed from v2 delivery scope                  |
| Conflict policy prompt/replace modes | De-scoped | Removed from v2 delivery scope                 |
| Version pinning and bundles  | De-scoped     | Removed from v2 delivery scope                  |
| Fuzzy package search mode    | De-scoped     | Removed from v2 delivery scope                  |
| Automated security update mode | De-scoped   | Removed from v2 delivery scope                  |
| Scheduler integration (`systemd`/cron) | De-scoped | Removed from v2 delivery scope              |

---

## Developer Features

| Feature                      | Status        | Notes                                           |
| ---------------------------- | ------------- | ----------------------------------------------- |
| Build templates              | De-scoped     | CMake/Autotools/Meson/Go/Rust templates removed from v2 scope |
| Cache strategy config        | De-scoped     | Distributed/pluggable cache providers removed from v2 scope |
| Dependency visualization     | De-scoped     | Graph export/visualization command removed from v2 scope |
| Strict config validation command | De-scoped | Dedicated schema validation command removed from v2 scope |
| Docker/Podman integration hooks | De-scoped | Removed from v2 scope |
| Build log capture            | Implemented   | `src/builder/`                                 |

---

## Data Model

| Entity                       | Status        | Notes                                           |
| ---------------------------- | ------------- | ----------------------------------------------- |
| Package records              | Implemented   | SQLite with FK constraints                     |
| Repository records           | Implemented   | Source-of-truth in DB                           |
| GPG key metadata             | Implemented   | DB + filesystem sync                           |
| Slot management              | Implemented   | Per-package version slots                      |
| History audit                | Implemented   | Action + details JSON                           |
| App configuration            | Implemented   | Custom name, desktop, hooks                    |

# Roadmap - Complete Feature List

## Completed ✓

### Core Functionality
- [x] Migration to Rust from Bash
- [x] Install packages using detected package manager
- [x] Remove packages using detected package manager
- [x] Update all packages
- [x] Refresh package cache

### History & Undo
- [x] History feature with embedded SQLite database
- [x] Undo capability for installs/removes

### Repository Support
- [x] Foreign repository support (DEB, RPM, tarball)
- [x] Add custom repositories
- [x] List configured repositories
- [x] Remove repositories
- [x] Search packages in repositories
- [x] Automatic GPG key detection

### Package Building
- [x] Automatic package building on Arch Linux
- [x] PKGBUILD generation for DEB packages
- [x] PKGBUILD generation for RPM packages
- [x] makepkg integration

### Tarball Support
- [x] Tarball repository configuration
- [x] Tarball installation across all distributions
- [x] Custom installation paths for tarballs

---

## In Progress 🚧

### Performance & Caching
- [ ] Repository metadata caching for faster searches
- [ ] Parallel package downloads
- [ ] Version caching improvements

### User Interface
- [ ] Multiple progress animations
- [ ] Enhanced CLI output

---

## Planned Features

### Package Format Support

#### Flatpak Support
- [ ] Install and setup Flatpak
- [ ] Manage Flatpak packages (install, update, remove)
- [ ] Flatpak repository management

#### Snap Support
- [ ] Install and setup Snap
- [ ] Manage Snap packages (install, update, remove)
- [ ] Snap repository management

#### AppImage Support
- [ ] Install and setup AppImages
- [ ] Manage AppImage packages (install, update, remove)
- [ ] AppImage integration

### Distribution Support

#### Alpine Linux
- [ ] Alpine package building
- [ ] APK repository support
- [ ] Alpine-specific optimizations

#### Additional Distributions
- [ ] Gentoo support (emerge)
- [ ] Void Linux support (xbps)
- [ ] Slackware support (slackpkg)
- [ ] BSD support (FreeBSD/NetBSD pkg)

### Advanced Features

#### Dependency & Conflict Management
- [ ] Package dependency resolution
- [ ] Package conflict detection
- [ ] Conflict resolution configuration
- [ ] Library compatibility checking

#### User Interface
- [ ] TUI (Text-based User Interface)
- [ ] Desktop Environment Installer (TUI)
- [ ] Interactive package selection
- [ ] Package upgrade notifications

#### Package Management
- [ ] Package version pinning
- [ ] Package groups/bundles
- [ ] Custom package scripts/hooks
- [ ] Package search with fuzzy matching
- [ ] Package signing and verification

#### Automation & Backup
- [ ] Automated security updates
- [ ] Integration with cron/systemd timers
- [ ] Automatic backup before operations
- [ ] System snapshot and restore

#### Distribution Building
- [ ] Cross-distribution package building (Debian, Ubuntu, Fedora)

#### Developer Features
- [ ] CMake GitHub project support
- [ ] Autotools GitHub project support
- [ ] Meson GitHub project support
- [ ] Go GitHub project support
- [ ] Rust GitHub project support

#### Infrastructure
- [ ] Distributed package caching
- [ ] Package dependency visualization
- [ ] Configuration file validation
- [ ] Integration with container managers (Docker, Podman)

---

## Flag Support

### Native Package Manager Flags
- [ ] pacman flags (e.g., `-Syu` for sync and update)
- [ ] dnf flags (e.g., `--refresh`)
- [ ] apt flags (e.g., `--yes`, `--no-install-recommends`)

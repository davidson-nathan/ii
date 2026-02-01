# Architecture

## Overview

ii is structured around a modular architecture with clear separation of concerns.

## Directory Structure

```
ii/
├── src/
│   ├── main.rs              # Entry point and CLI handling
│   ├── cli.rs               # Command-line argument parsing
│   ├── config.rs            # Configuration management
│   ├── distro.rs            # Distribution detection
│   ├── package_manager.rs   # Package manager abstraction
│   ├── history.rs           # SQLite-based operation history
│   ├── error.rs             # Error types and handling
│   ├── download.rs          # HTTP downloads with verification
│   ├── repo/                # Repository management
│   │   ├── manager.rs       # Repository manager
│   │   ├── deb.rs           # DEB repository handling
│   │   ├── rpm.rs           # RPM repository handling
│   │   └── tarball.rs       # Tarball repository handling
│   └── builder/             # Package building
│       ├── pkgbuild.rs      # PKGBUILD generation
│       └── makepkg.rs       # makepkg integration
```

## Key Components

### Package Manager Abstraction

The [`package_manager.rs`](src/package_manager.rs) module provides a unified interface for different distribution package managers:

- **apt** (Debian/Ubuntu)
- **dnf** (Fedora/RHEL)
- **pacman** (Arch Linux)
- **zypper** (openSUSE)
- **apk** (Alpine)

### Repository System

The [`repo/`](src/repo/) module handles:

- Repository configuration and parsing
- Package metadata fetching
- GPG key management
- Package download and installation

### Cross-Distro Package Building

On Arch Linux, ii can build DEB and RPM packages using automatically generated PKGBUILDs:

1. Download foreign package (DEB/RPM)
2. Generate PKGBUILD for conversion
3. Build using makepkg
4. Install the converted package

### History Tracking

SQLite-based operation tracking with undo capability. Each operation (install, remove, update) is recorded with timestamp and can be reversed.

## Configuration

ii supports two operation modes:

- **System-wide**: Configuration in `/etc/ii`, requires root
- **User-local**: Configuration in `~/.config/ii`, no sudo required

Automatic detection based on whether running as root.

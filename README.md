# ii v2.0 - Install It

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)
[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-linux-lightgrey.svg)](https://github.com/nathansandev/ii)
[![Version](https://img.shields.io/badge/version-2.0.0-blue.svg)](https://github.com/nathansandev/ii/releases)

**Install It (ii)** is a universal package manager written in Rust that provides a unified interface for managing packages across different Linux distributions.

## Features

### Core Features
- **Unified Package Management**: Install, remove, update, and refresh packages across different distributions
- **Multi-Distro Support**: Works with Debian/Ubuntu, Fedora/RHEL, Arch Linux, openSUSE, and Alpine
- **Foreign Repository Support**: Add and search DEB, RPM, and tarball repositories
- **Automatic Package Building**: On Arch Linux, automatically build DEB and RPM packages using PKGBUILD
- **Tarball Installation**: Install packages from tarballs across all Linux distributions
- **History Tracking**: Full operation history with undo capability
- **Structured Logging**: Detailed logging with both console and file output

### Repository Management
- Add custom DEB repositories with distribution and component support
- Add custom RPM repositories
- Add tarball sources with custom install paths
- Search packages across all configured repositories

### Automatic Package Building (Arch Linux)
- Automatic detection of foreign packages
- PKGBUILD generation for DEB and RPM packages
- Integration with makepkg for building
- Support for package conflicts and provides

### Tarball Installation
- Automatic installation from tarball repositories
- Support for custom installation paths
- Automatic dependency handling
- Works across all supported Linux distributions

## Installation

### From Source
```bash
git clone https://github.com/yourusername/ii.git
cd ii
make build
sudo make install
```

The install script will create:
- **System directories** (with sudo): `/etc/ii`, `/var/lib/ii`, `/var/cache/ii`, `/var/log/ii`
- **User directories** (no sudo): `~/.config/ii`, `~/.local/share/ii`, `~/.cache/ii`

All directories are created with `0o755` permissions (readable/executable by all, writable by owner).

### From Cargo
```bash
cargo install ii
```

When installing from Cargo, user directories will be created automatically on first run. For system-wide installation, use the install script.

## Usage

### Basic Commands

```bash
# Install packages
ii install package_name

# Install multiple packages
ii install neovim git curl

# Remove packages
ii remove package_name

# Update all packages
ii update

# Refresh package cache
ii refresh

# Refresh and install (recommended)
ii ri package_name

# Show operation history
ii history
ii history --limit 10

# Undo an operation
ii undo 5
```

### Repository Management

```bash
# Add a DEB repository
ii repo add deb my-repo https://deb.example.com focal main

# Add an RPM repository
ii repo add rpm my-repo https://rpm.example.com

# Add a tarball repository
ii repo add tarball my-tarballs https://example.com/tarballs

# ⚠️ IMPORTANT: Quote URLs with special characters like &, ?, or spaces
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64'

# List configured repositories
ii repo list

# Remove a repository
ii repo remove my-repo

# Search for a package in repositories
ii search package_name
```

### Package Building

```bash
# Build a package from PKGBUILD
ii build ./path/to/PKGBUILD

# Build and install
ii build ./path/to/PKGBUILD --install
```

### Tarball Installation

```bash
# Install from a tarball repository
ii install package_name

# Install from a specific tarball URL
ii install https://example.com/package.tar.gz

# Install with custom install path
ii install --path /custom/path package_name
```

### Version

```bash
ii version
```

### Advanced Usage Examples

#### Installing from Foreign Repositories

On Arch Linux, ii can automatically build and install packages from DEB and RPM repositories:

```bash
# Add a DEB repository
ii repo add deb vscode https://packages.microsoft.com/repos/vscode stable main

# Install a package (ii will automatically build it)
ii install code

# The process:
# 1. Search for the package in configured repos
# 2. Download the DEB package
# 3. Generate a PKGBUILD
# 4. Build using makepkg
# 5. Install the built package
```

This approach removes the need for AUR by directly using Debian and Fedora repositories, automatically generating PKGBUILD files and building packages on the fly.

#### Installing from Tarball Repositories

ii can automatically install packages from tarball repositories across all Linux distributions:

```bash
# Add a tarball repository
ii repo add tarball my-tarballs https://example.com/tarballs

# Install a package (ii will automatically download and install it)
ii install package_name

# The process:
# 1. Search for the package in configured repos
# 2. Download the tarball package
# 3. Extract and install to the appropriate location
# 4. Register the installation in history
```

#### Managing Multiple Repositories

```bash
# Add multiple repositories
ii repo add deb ubuntu-main https://archive.ubuntu.com/ubuntu jammy main
ii repo add deb ubuntu-universe https://archive.ubuntu.com/ubuntu jammy universe
ii repo add rpm fedora https://download.fedoraproject.org/pub/fedora/linux/releases

# List all repositories
ii repo list

# Search across all repositories
ii search neovim

# Remove a repository
ii repo remove ubuntu-main
```

#### Using History and Undo

```bash
# View recent operations
ii history

# View last 5 operations
ii history --limit 5

# Undo a specific operation
ii undo 3

# Undo with verbose output
ii undo --verbose 3
```

#### Debugging and Troubleshooting

```bash
# Enable verbose output
ii --verbose install neovim

# Enable debug logging
RUST_LOG=debug ii install neovim

# Enable trace logging (most verbose)
RUST_LOG=trace ii install neovim

# View log file
tail -50 ~/.config/ii/ii.log
```

#### Custom Configuration Directory

```bash
# Use a custom configuration directory
II_CONFIG_DIR=/custom/path ii install neovim
```

### Common Workflows

#### Fresh System Setup

```bash
# Update system packages
ii update

# Install essential tools
ii install neovim git curl wget tmux

# Add useful repositories
ii repo add deb vscode https://packages.microsoft.com/repos/vscode stable main
ii repo add tarball my-tarballs https://example.com/tarballs

# Install from added repositories
ii ri code
ii ri package_name
```

#### Development Environment

```bash
# Install development tools
ii install rust cargo nodejs npm

# Add language-specific repositories
ii repo add deb golang https://go.googlesource.com/dl/debian stable main

# Install language tools
ii ri golang-go
```

#### Package Management Workflow

```bash
# Always refresh before installing
ii ri package_name

# Check history if something goes wrong
ii history

# Undo if needed
ii undo <id>

# Keep system updated
ii update
```

For complete command documentation, see [docs/commands.md](docs/commands.md).

## Configuration

ii supports two configuration modes: **system-wide** and **user-local**.

### System-wide vs User-local Mode

**System-wide mode** (requires root/sudo):
- Configuration: `/etc/ii`
- Data: `/var/lib/ii`
- Cache: `/var/cache/ii`
- Logs: `/var/log/ii`
- Used when running as root or with `--system` flag
- Requires sudo for installation and directory creation

**User-local mode** (no sudo required):
- Configuration: `~/.config/ii`
- Data: `~/.local/share/ii`
- Cache: `~/.cache/ii`
- Used when running as normal user or with `--user` flag
- No sudo required for any operations

### Auto-detection

By default, ii automatically detects the appropriate mode:
- Running as root → system-wide mode
- Running as normal user → user-local mode

### Manual Mode Selection

You can force a specific mode using flags:

```bash
# Force system-wide mode (requires root/sudo)
sudo ii --system install package_name

# Force user-local mode (no sudo required)
ii --user install package_name
```

### Directory Structure

**User-local directories** (`~/.config/ii/`, `~/.local/share/ii/`, `~/.cache/ii/`):
```
~/.config/ii/
├── repos/              # Repository configurations
│   ├── my-repo.toml
│   └── another-repo.toml
├── keys/               # GPG keys
├── build/              # Build directory
└── ii.log              # Log file

~/.local/share/ii/
└── ii.db              # History database

~/.cache/ii/
└── [downloaded packages]
```

**System-wide directories** (`/etc/ii/`, `/var/lib/ii/`, `/var/cache/ii/`, `/var/log/ii/`):
```
/etc/ii/
├── repos/              # Repository configurations
│   ├── my-repo.toml
│   └── another-repo.toml
├── keys/               # GPG keys
└── build/              # Build directory

/var/lib/ii/
└── ii.db              # History database

/var/cache/ii/
└── [downloaded packages]

/var/log/ii/
└── ii.log              # Log file
```

### Permissions

All directories are created with `0o755` permissions (readable/executable by all, writable by owner), which is the standard for user-accessible directories. System directories are created by the install script with sudo and owned by root.

### Example Repository Configuration

```toml
# repos/my-repo.toml
name = "my-repo"
url = "https://deb.example.com"
enabled = true

[repo_type]
type = "deb"
dist = "jammy"
component = "main"
```

## Supported Distributions

| Distribution | Package Manager | Native Support | Build Support |
| ------------ | --------------- | -------------- | ------------- |
| Ubuntu       | apt             | ✓              | -             |
| Debian       | apt             | ✓              | -             |
| Linux Mint   | apt             | ✓              | -             |
| Fedora       | dnf             | ✓              | -             |
| RHEL/CentOS  | dnf             | ✓              | -             |
| Arch Linux   | pacman          | ✓              | ✓             |
| Manjaro      | pacman          | ✓              | ✓             |
| openSUSE     | zypper          | ✓              | -             |
| Alpine       | apk             | ✓              | -             |

## Architecture

```
ii/
├── src/
│   ├── main.rs              # Entry point and command handlers
│   ├── cli.rs               # CLI argument parsing
│   ├── config.rs            # Configuration management
│   ├── distro.rs            # Distribution detection
│   ├── package_manager.rs   # Package manager abstraction
│   ├── history.rs           # SQLite history database
│   ├── error.rs             # Error handling
│   ├── download.rs          # HTTP downloads with verification
│   ├── repo/                # Repository management
│   │   ├── manager.rs       # Repository manager
│   │   ├── deb.rs           # DEB parser
│   │   ├── rpm.rs           # RPM parser
│   │   └── tarball.rs       # Tarball handler
│   └── builder/             # Package building
│       ├── pkgbuild.rs      # PKGBUILD generator
│       └── makepkg.rs       # Makepkg wrapper
├── tests/                   # Unit and integration tests
└── docs/                    # Documentation
```

## Building Packages

When a package is not found in native repositories, ii will:

1. Search in configured foreign repositories
2. Download the package file
3. Generate a PKGBUILD for conversion
4. Build the package using makepkg
5. Install the built package

### PKGBUILD Generation

ii generates PKGBUILDs for:
- DEB packages (converted to Arch format)
- RPM packages (converted to Arch format)

This allows Arch Linux users to install packages from Debian and Fedora repositories without needing AUR, as ii automatically handles the conversion and building process.

## Installing from Tarballs

When a package is not found in native repositories, ii will:

1. Search in configured foreign repositories
2. Download the tarball package
3. Extract and install to the appropriate location
4. Register the installation in history

### Tarball Support

ii supports installation from:
- Tarball repositories (configured via `ii repo add tarball`)
- Direct tarball URLs
- Custom installation paths for flexibility

## Development

### Building
```bash
make build      # Release build
make debug      # Debug build
make test       # Run tests
make lint       # Run clippy
make fmt        # Format code
make check      # Full check (fmt + lint + test)
```

### Documentation
```bash
make doc        # Generate API docs
```

For detailed command documentation, see [docs/commands.md](docs/commands.md).
For API documentation, see [docs/api.md](docs/api.md).
For architecture documentation, see [docs/architecture.md](docs/architecture.md).

## License

GNU General Public License v3.0 - see LICENSE file for details.

---

## Troubleshooting

### Common Issues

#### Permission Denied Errors

**Problem**: Operations fail with "permission denied" errors.

**Solution**: ii uses different modes depending on your needs:

```bash
# For user-local operations (no sudo required)
ii --user install package_name

# For system-wide operations (requires sudo)
sudo ii --system install package_name

# Auto-detection: ii will use system mode when running as root,
# user mode when running as normal user
ii install package_name
```

**Note**: User directories have normal permissions (0o755) and don't require sudo. System directories are created during installation with sudo.

#### Package Not Found

**Problem**: `ii install package` fails with "package not found"

**Solutions**:
1. Check if the package name is correct
2. Refresh the package cache: `ii refresh`
3. Try `ii ri package` to refresh and install
4. Add a repository that contains the package
5. On Arch Linux, ii will attempt to build from foreign repositories
6. ii will attempt to install from tarball repositories

#### Repository Issues

**Problem**: Repository operations fail

**Solutions**:
1. Verify the repository URL is accessible
2. Check network connectivity
3. For DEB repos, ensure distribution and component are correct
4. View logs at `~/.config/ii/ii.log` for detailed error messages

#### Command Runs in Background

**Problem**: Command appears to run in background (shows `[1]` job number)

**Cause**: Your URL contains special shell characters like `&`, `?`, or spaces that the shell interprets.

**Solution**: Always quote URLs that contain special characters:

```bash
# WRONG - This runs in background due to & character
ii repo add tarball vscode https://code.visualstudio.com/sha/download?build=stable&os=linux-x64

# CORRECT - URL is quoted
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64'
```

**Why this happens**: In bash and other shells, the `&` character is a special operator that backgrounds a process. When you use a URL like `https://example.com?param=value&other=value`, the shell sees `&other` as a background command. Quoting the URL prevents the shell from interpreting these special characters.

#### Build Failures (Arch Linux)

**Problem**: Package building fails with makepkg errors

**Solutions**:
1. Ensure base-devel package is installed: `pacman -S base-devel`
2. Check available disk space
3. Verify PKGBUILD has correct source URLs
4. Check dependencies in the PKGBUILD

#### Database/Lock Issues

**Problem**: "database locked" or similar SQLite errors

**Solutions**:
1. Ensure no other ii instances are running
2. Remove stale lock files if necessary
3. Check file permissions in your config directory:
   - User mode: `~/.config/ii/` and `~/.local/share/ii/`
   - System mode: `/etc/ii/` and `/var/lib/ii/`

### Log Files

ii logs operations to different locations depending on mode:
- User mode: `~/.config/ii/ii.log`
- System mode: `/var/log/ii/ii.log`

For debugging:
```bash
# View recent log entries (user mode)
tail -50 ~/.config/ii/ii.log

# View recent log entries (system mode)
sudo tail -50 /var/log/ii/ii.log

# Enable debug logging
RUST_LOG=debug ii install package_name
```

### Getting Help

1. Check this troubleshooting guide
2. Review log files for detailed error messages
3. Run with `--verbose` flag for more output
4. Open an issue on GitHub with:
   - OS and version
   - ii version (`ii version`)
   - Complete error message
   - Steps to reproduce

## Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Run tests and linting
5. Submit a pull request

## Roadmap

Here's what's in store for `ii`:

### Completed Features ✅
- [x] **Migration to Rust**: Project migrated from Bash to Rust
- [x] **Install packages**: Install packages using detected package manager
- [x] **Remove packages**: Remove packages using detected package manager
- [x] **History Feature**: Embedded SQLite database for tracking all operations
- [x] **Undo Feature**: Rollback installs/uninstalls from history
- [x] **Foreign Repository Support**: Add and search DEB, RPM, and tarball repositories
- [x] **Automatic Package Building**: Automatic PKGBUILD generation and building on Arch Linux
- [x] **Tarball Installation**: Automatic installation from tarball repositories across all distributions

### Planned Features 🚧

#### Flag Support
- [ ] Add `pacman` flags (e.g., `-Syu` for sync and update)
- [ ] Add `dnf` flags (e.g., `--refresh`)
- [ ] Add `apt` flags (e.g., `--yes`, `--no-install-recommends`)

#### User Interface
- [ ] **TUI Mode**: Add a text-based user interface
- [ ] **Desktop Environment Installer**: TUI to install window managers or desktop environments
- [ ] **Multiple progress animations**: Enhance the CLI with dynamic progress indicators

#### Package Format Support
- [ ] **Flatpak support**: Install and setup Flatpak, and manage packages (install, update, remove)
- [ ] **Snap support**: Install and setup Snap, and manage packages (install, update, remove)
- [ ] **AppImage support**: Install and setup AppImages, and manage packages (install, update, remove)

#### Alpine Linux Support
- [ ] **Alpine package building**: Automatic package building for Alpine Linux
- [ ] **APK repository support**: Enhanced support for Alpine package repositories
- [ ] **Alpine-specific optimizations**: Performance improvements for Alpine Linux

#### GitHub Project Support
- [ ] **CMake GitHub project support**: Install and setup CMake projects from GitHub, and manage packages (install, update, remove)
- [ ] **Autotools GitHub project support**: Install and setup Autotools projects from GitHub, and manage packages (install, update, remove)
- [ ] **Meson GitHub project support**: Install and setup Meson projects from GitHub, and manage packages (install, update, remove)
- [ ] **Go GitHub project support**: Install and setup Go projects from GitHub, and manage packages (install, update, remove)
- [ ] **Rust GitHub project support**: Install and setup Rust projects from GitHub, and manage packages (install, update, remove)

#### Advanced Features
- [ ] Repository metadata caching for faster searches
- [ ] Parallel package downloads
- [ ] Package dependency resolution
- [ ] Interactive package selection
- [ ] Package upgrade notifications
- [ ] Configuration file validation
- [ ] Package groups/bundles
- [ ] Automatic backup before operations
- [ ] Package conflict detection and resolution
- [ ] Custom package scripts/hooks
- [ ] Package search with fuzzy matching
- [ ] Package signing and verification
- [ ] Distributed package caching

#### Long-term Goals
- [ ] **Gentoo Support**: Add support for Gentoo (`emerge`)
- [ ] **Void Linux Support**: Add support for Void Linux (`xbps`)
- [ ] **Slackware Support**: Add support for Slackware (`slackpkg`)
- [ ] **BSD Support**: Add support for FreeBSD and NetBSD (`pkg`)
- [ ] Integration with container managers (Docker, Podman)
- [ ] Package version pinning
- [ ] System snapshot and restore
- [ ] Package dependency visualization
- [ ] Automated security updates


#### Package Management Enhancements
- [ ] **Conflict Resolution**: Prevent duplicate package installations by default, with optional configuration to allow multiple versions from different sources (e.g., Arch, Debian, Ubuntu, Fedora variants of the same package)
- [ ] **Dependency Resolution**: Automatic dependency tracking and resolution across native and foreign packages
- [ ] **Cross-Distribution Package Building**: Extend automatic package building support to Debian, Ubuntu, and Fedora (similar to the existing Arch Linux PKGBUILD generation)
- [ ] **Library Compatibility Checking**: Verify cross-distribution package compatibility by analyzing library versions and dependencies, with warnings for potential incompatibilities
- [ ] **Automated Updates**: Integration with cron or systemd timers for automatic system updates

## Acknowledgments

- Original ii Bash implementation
- The Rust ecosystem for excellent crates
- Arch Linux Package Manager (pacman/makepkg)

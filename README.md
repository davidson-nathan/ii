# ii - Universal Package Manager

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)
[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-linux-lightgrey.svg)](https://github.com/nathansandev/ii)
[![Version](https://img.shields.io/badge/version-0.1.0-blue.svg)](https://github.com/nathansandev/ii/releases)

**ii** is a Rust-based universal package manager that provides a unified interface for managing packages across different Linux distributions.

## Features

- **Multi-distro Support**: Works with Debian/Ubuntu, Fedora/RHEL, Arch Linux, openSUSE, and Alpine
- **Cross-distro Package Installation**: Install DEB and RPM packages on any distribution via automatic PKGBUILD generation (Arch Linux)
- **Tarball Repositories**: Configure and install from tarball repositories across all supported distributions
- **Git Release Installs**: Install from GitHub/GitLab release assets with `git:` URLs
- **Slot-Aware Installs**: Keep multiple variants (for example stable/nightly) side-by-side
- **Themeable Unified Output**: Consistent output API with default/dark/light/monochrome themes
- **AppImage Workflow**: Install/remove AppImage packages with tracked metadata
- **Cache Management**: Targeted and global cache cleanup (`downloads`, `git`, `repo`, `expired`)
- **Repository Management**: Add and manage DEB, RPM, and tarball repositories with automatic GPG key detection
- **Operation History**: Track all package operations with SQLite-based history and undo capability
- **Structured Logging**: Detailed logging with console and file output for troubleshooting

## Quick Start

```bash
# Install from source
git clone https://github.com/nathansandev/ii.git
cd ii
make build
sudo make install

# Or install via cargo
cargo install ii

# Install packages
ii install htop git curl

# Install from a git release
ii install git:https://github.com/sharkdp/bat --format tar.gz

# Install to a named slot
ii install git:https://github.com/neovim/neovim --slot nightly

# Refresh and install (recommended)
ii ri htop

# Add a repository
ii repo add deb vscode https://packages.microsoft.com/repos/vscode stable main

# View history
ii history

# Undo an operation
ii undo 5
```

## Supported Distributions

| Distribution  | Native Support | Build Support |
| ------------- | -------------- | ------------- |
| Ubuntu/Debian | ✓              | -             |
| Fedora/RHEL   | ✓              | -             |
| Arch Linux    | ✓              | ✓             |
| openSUSE      | ✓              | -             |
| Alpine        | ✓              | -             |

## Installation

### From Source

```bash
git clone https://github.com/nathansandev/ii.git
cd ii
make build
sudo make install
```

The install script creates:
- **System directories**: `/etc/ii`, `/var/lib/ii`, `/var/cache/ii`, `/var/log/ii`
- **User directories**: `~/.config/ii`, `~/.local/share/ii`, `~/.cache/ii`

### From Cargo

```bash
cargo install ii
```

User directories are created automatically on first run. For system-wide installation, use the install script.

## Roadmap

### Completed Features

- [x] Migration to Rust
- [x] Install packages
- [x] Remove packages
- [x] Update packages
- [x] Refresh packages
- [x] History feature with SQLite database
- [x] Undo capability
- [x] Foreign repository support (DEB, RPM, tarball)
- [x] Automatic package building (Arch Linux PKGBUILD)
- [x] Tarball installation

### In Progress

- [ ] Repository metadata caching
- [ ] Parallel package downloads

### Future Plans

- [ ] TUI mode
- [ ] Flatpak support
- [ ] Snap support
- [ ] AppImage support
- [ ] Additional distribution support (Gentoo, Void, Slackware, BSD)
- [ ] Package dependency resolution
- [ ] Package conflict detection
- [ ] Interactive package selection
- [ ] Package search with fuzzy matching
- [ ] Automated security updates

See the [full roadmap](docs/roadmap.md) for complete details.

## Documentation

- [Command Reference](docs/commands.md) - Complete command documentation
- [Configuration Guide](docs/configuration.md) - Configuration options
- [Output System](docs/output.md) - Unified output API and themes
- [Git Releases](docs/git-releases.md) - `git:` URL installs and asset selection
- [Cross Install (Arch)](docs/cross-install-arch.md) - Arch-focused DEB/RPM/TAR cross-install scenarios
- [Slots](docs/slots.md) - Multi-version install slots
- [AppImage](docs/appimage.md) - AppImage install/remove workflow
- [Full Roadmap](docs/roadmap.md) - Detailed feature roadmap

## License

GNU General Public License v3.0 - see [LICENSE](LICENSE) for details.

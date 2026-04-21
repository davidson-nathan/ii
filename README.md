# ii - Install It

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)
[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-linux-lightgrey.svg)](https://github.com/nathansandev/ii)

A unified package management interface for Linux. Install packages from any source on any distribution.

## Features

- **Cross-distribution support**: Works on Debian/Ubuntu, Fedora/RHEL, and Arch Linux
- **Universal package installation**: Install DEB, RPM, and tarball packages on any distribution
- **Git release integration**: Install directly from GitHub/GitLab release assets
- **Version management**: Keep multiple versions side-by-side (e.g., stable and nightly builds)
- **AppImage support**: Install and manage AppImage packages with tracked metadata
- **Repository management**: Add and manage DEB, RPM, and tarball repositories
- **Operation history**: Track and undo package operations

## Installation

```bash
curl -fsSL https://raw.githubusercontent.com/nathansandev/ii/main/install.sh | sudo bash
```

## Building from Source

```bash
git clone https://github.com/nathansandev/ii.git
cd ii
make build
sudo make install
```

## Quick Start

### Basic Package Management

```bash
# Install packages
ii package-name

# Install by source type
ii deb:firefox
ii rpm:google-chrome-stable
ii tar:vscode
ii git:https://github.com/sharkdp/bat
ii appi:https://example.com/MyTool-x86_64.AppImage
ii flatpak:com.spotify.Client

# Remove packages
ii remove package-name

# Refresh package metadata only
ii refresh

# Update installed packages only
ii update

# Refresh and update everything
ii

# Search for packages
ii search query

# View operation history
ii history
```

### Cross-Distribution Installation

Install packages from other distributions using their native package formats:

```bash
# Install DEB packages (e.g., Firefox on Fedora)
ii deb:firefox

# Install RPM packages (e.g., Chrome on Ubuntu)
ii rpm:google-chrome-stable
```

This allows you to install Debian packages on Fedora or Arch Linux, or RPM packages on Ubuntu or Arch Linux, bridging the gap between Linux distributions.

### Tarball Packages

Install pre-built binaries distributed as tarball archives:

```bash
# Install from tarball repositories
ii tar:vscode

# Install with specific format
ii tar:vscode --format tar.xz
```

Tarball packages are universal and work on any Linux distribution, making them ideal for applications that don't provide distro-specific packages.

### Git Release Installation

Install directly from GitHub releases:

```bash
# Install latest release
ii git:https://github.com/sharkdp/bat

# Install specific version
ii git:https://github.com/sharkdp/bat --version v0.26.1
```

Git installation automatically detects your platform and downloads the correct asset. GitLab is also supported.

### AppImage Installation

Install AppImage packages directly from URLs:

```bash
# Install AppImage
ii appi:https://example.com/MyTool-x86_64.AppImage

# Install with slot support
ii appi:https://example.com/MyTool-x86_64.AppImage --slot nightly
```

AppImage packages are self-contained applications that include all dependencies. They work on any Linux distribution and support slots for multiple versions.

### Flatpak Installation

Install Flatpak applications from Flathub:

```bash
# Install Flatpak application
ii flatpak:com.spotify.Client

# Install specific version
ii flatpak:com.spotify.Client//stable
```

Flatpak is a universal package format for Linux that includes all dependencies and isolates applications from the host system.

### Adding Repositories

```bash
# Add tarball repository
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64' --archive-type tar.gz

# Add DEB repository
ii repo add deb mozilla https://packages.mozilla.org/apt --dist mozilla --component main --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg

# Add RPM repository
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo

# Refresh repository metadata
ii refresh
```

### Operation History

```bash
# View operation history
ii history

# Undo an operation
ii undo <operation-id>
```

### Running Applications

Run installed packages directly through `ii`:

```bash
# Run default version
ii run lazygit

# Run specific version using slot syntax
ii run lazygit@v0.61

# Run specific version using flag
ii run lazygit --slot v0.61
```

**Slots** allow you to maintain multiple versions side-by-side:

```bash
# Install different versions in different slots
ii git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii git:https://github.com/jesseduffield/lazygit --slot v0.61

# Run specific versions
ii run lazygit@v0.60
ii run lazygit@v0.61
```

When you install packages without specifying a slot, they use the `default` slot. Use `--slot` during installation to create named slots for multiple versions.

### Git Installation

Some packages contain multiple binaries (e.g., language runtimes with formatters, linters, package managers). Choose how to install them:

#### Option 1: Auto-Detect (Default)
Let `ii` automatically select the best binary:

```bash
ii git:https://github.com/nathansandev/tulipscript
# → Links the most important binary (typically the package manager or runtime)
```

#### Option 2: Component Selection
Install a specific binary from the package:

```bash
# Install just the package manager
ii git:https://github.com/nathansandev/tulipscript --component garden
# → Creates: ~/.local/bin/garden

# Install just the language VM
ii git:https://github.com/nathansandev/tulipscript --component soilvm
# → Creates: ~/.local/bin/soilvm
```

#### Option 3: Full Toolchain
Install all binaries (useful for language development):

```bash
ii git:https://github.com/nathansandev/tulipscript --link-all
# → Links ALL executables from the package
# → Creates: ~/.local/bin/garden
# → Creates: ~/.local/bin/soilvm
# → Creates: ~/.local/bin/tlp
# → Creates: ~/.local/bin/tulipfmt
```

**Use cases for each approach:**
- **Auto-detect** - End users installing applications (VS Code, Firefox)
- **Component** - Installing specific tools (package manager, linter only)
- **Full toolchain** - Language developers needing all tools (formatters, linters, VM)

### Post-Installation Hooks

Packages can define post-installation hooks that run automatically after installation. These hooks are useful for performing additional setup tasks like:

- Registering file type associations
- Setting up default configurations
- Running initialization scripts
- Installing additional dependencies

Hooks are configured in the package's app configuration and execute in the package's installation directory. Hook output is logged, and any errors are reported to help with troubleshooting.

## Supported Distributions

| Distribution  | Package Management | Cross-Install | Git Releases | Tar Installs | AppImage Installs |
| ------------- | :----------------: | :-----------: | :----------: | :----------: | :---------------: |
| Ubuntu/Debian |         ✓          |       ✗       |      ✓       |      ✓       |         ✓         |
| Fedora/RHEL   |         ✓          |       ✗       |      ✓       |      ✓       |         ✓         |
| Arch Linux    |         ✓          |       ✓       |      ✓       |      ✓       |         ✓         |

## Architecture

ii uses a modular architecture organized by package type. Each package module is self-contained with its own install, remove, undo, and output logic:

```
src/app/
├── native/     # Native package manager (apt/pacman/dnf/zypper)
├── cross/      # Cross-distro packages (DEB/RPM/Tarball/Zst)
├── git/        # Git release packages (GitHub/GitLab)
├── appimage/   # AppImage packages
├── flatpak/    # Flatpak packages
├── tar/        # Tarball packages
├── common/     # Shared utilities (slots, cleanup, conflict resolution)
└── workflow/   # CLI workflow orchestration
```

Key features:
- **Smart Routing**: Automatically uses native package manager when package format matches (e.g., `.deb` on Debian)
- **Repo Management Separation**: Respects each distro's philosophy (Arch: read-only, Debian: apt wrapper, Fedora: dnf wrapper)
- **Self-Contained Modules**: Each package type has its own undo and output handling
- **Privilege Separation**: Downloads and extractions run as unprivileged workers when running as root

## Privilege Handling

### System Mode vs User Mode

`ii` supports two operation modes:

#### System Mode (`sudo ii`)

- **Paths**: `/etc/ii`, `/var/cache/ii`, `/var/lib/ii`
- **Native Packages**: Required for apt/pacman/dnf operations
- **Cross-Distro**: Installs to system-wide locations
- **Recommended**: When managing system packages

#### User Mode (`ii`)

- **Paths**: `~/.config/ii`, `~/.cache/ii`, `~/.local/share/ii`
- **Native Packages**: Not supported (requires system mode)
- **Cross-Distro**: Installs to user-local directories
- **Recommended**: For user-level package management

### Important Notes

1. **Native Package Operations** (apt, pacman, dnf):
   - Only work in system mode (requires root)
   - Auto-detected when running `sudo ii`
   - Run `sudo ii refresh` before installing native packages

2. **Cross-Distro Packages** (deb, rpm, tar, git):
   - Work in both system and user modes
   - Prefer user mode for user-level installations
   - Use `--system` flag for system-wide installation

3. **Privilege Separation**:
   - When running as root, downloads and extractions are delegated to unprivileged worker processes
   - Workers verify they are NOT running as root before executing
   - Build operations drop privileges during compilation
   - If privilege dropping fails, operations abort securely rather than running as root

See [ARCHITECTURE.md](ARCHITECTURE.md) for detailed module documentation and [REPO_MANAGEMENT.md](REPO_MANAGEMENT.md) for repo management details.

## Documentation

For detailed usage information, see the [documentation](docs/):

- [Command Reference](docs/commands.md) - Complete CLI documentation
- [Configuration Guide](docs/configuration.md) - Configuration options
- [Cross-Distro Installation](docs/cross-install.md) - Installing DEB/RPM packages from other distributions
- [Tarball Installation](docs/tarball.md) - Installing tarball packages
- [Git Releases](docs/git-releases.md) - Installing from GitHub/GitLab releases
- [AppImage Workflow](docs/appimage.md) - AppImage package management
- [Slots](docs/slots.md) - Version management

## License

[GNU General Public License v3.0](LICENSE)

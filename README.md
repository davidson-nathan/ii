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

### Installing Packages

```bash
# Install by package name (uses native package manager)
ii package-name

# Install by source type
ii deb:firefox
ii rpm:google-chrome-stable
ii tar:vscode
ii git:https://github.com/sharkdp/bat
ii appi:https://example.com/MyTool-x86_64.AppImage
ii flatpak:com.spotify.Client
```

### Removing Packages

```bash
ii remove package-name
```

### Updating Packages

```bash
# Refresh package metadata only
ii refresh

# Update installed packages only
ii update

# Refresh and update everything
ii
```

## Package Sources

### Cross-Distribution Installation

Install packages from other distributions using their native package formats:

```bash
# Install a DEB package on Fedora or Arch
ii deb:firefox

# Install an RPM package on Ubuntu or Arch
ii rpm:google-chrome-stable
```

### Tarball Packages

Install pre-built binaries distributed as tarball archives:

```bash
ii tar:vscode

# Specify format
ii tar:vscode --format tar.xz
```

Tarball packages work on any Linux distribution and are ideal for applications that don't provide distro-specific packages.

### Git Releases

Install directly from GitHub or GitLab releases:

```bash
# Install latest release
ii git:https://github.com/sharkdp/bat

# Install specific version
ii git:https://github.com/sharkdp/bat --version v0.26.1
```

ii automatically detects your platform and downloads the correct asset.

#### Multi-Binary Packages

Some packages contain multiple binaries (e.g., language runtimes with formatters, linters, package managers). Choose how to install them:

**Auto-detect** (default) — let ii select the best binary:

```bash
ii git:https://github.com/nathansandev/tulipscript
# → Links the most important binary (typically the package manager or runtime)
```

**Component selection** — install a specific binary:

```bash
ii git:https://github.com/nathansandev/tulipscript --component garden
# → Creates: ~/.local/bin/garden

ii git:https://github.com/nathansandev/tulipscript --component soilvm
# → Creates: ~/.local/bin/soilvm
```

**Full toolchain** — install all binaries:

```bash
ii git:https://github.com/nathansandev/tulipscript --link-all
# → Links ALL executables from the package
# → Creates: ~/.local/bin/garden, soilvm, tlp, tulipfmt
```

- **Auto-detect** — End users installing applications (VS Code, Firefox)
- **Component** — Installing specific tools (package manager, linter only)
- **Full toolchain** — Language developers needing all tools (formatters, linters, VM)

### AppImage

Install AppImage packages directly from URLs:

```bash
ii appi:https://example.com/MyTool-x86_64.AppImage
```

AppImage packages are self-contained and work on any Linux distribution.

### Flatpak

Install Flatpak applications from Flathub:

```bash
ii flatpak:com.spotify.Client

# Install from a specific branch
ii flatpak:com.spotify.Client//stable
```

## Repositories

Add and manage DEB, RPM, and tarball repositories:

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

## Version Management

### Slots

Slots allow you to maintain multiple versions of a package side-by-side:

```bash
# Install different versions in different slots
ii git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii git:https://github.com/jesseduffield/lazygit --slot v0.61

# Install with a named slot
ii appi:https://example.com/MyTool-x86_64.AppImage --slot nightly
```

When you install without specifying a slot, the `default` slot is used.

### Running Applications

Run installed packages directly through ii:

```bash
# Run default version
ii run lazygit

# Run specific version by slot
ii run lazygit@v0.60
ii run lazygit@v0.61
```

## Search & History

```bash
# Search for packages
ii search query

# View operation history
ii history

# Undo an operation
ii undo <operation-id>

# List installed packages
ii list

# List packages by type
ii list git:
ii list tar:
ii list deb:
ii list native:

# List packages with updates available
ii list --updates

# List packages with slot information
ii list --slots
```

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

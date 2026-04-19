# ii - Install It

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)
[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-linux-lightgrey.svg)](https://github.com/nathansandev/ii)

A unified package management interface for Linux. Install packages from any source on any distribution.

## Features

- **Cross-distribution support**: Works on Debian/Ubuntu, Fedora/RHEL, Arch Linux, openSUSE, and Alpine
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
ii install neovim git

# Remove packages
ii remove package-name

# Update package lists
ii update

# Upgrade all packages
ii upgrade

# Search for packages
ii search query

# View package information
ii info package-name
```

### Cross-Distribution Installation

Install packages from other distributions using prefix syntax:

```bash
# Install from tarball repositories
ii install tar:vscode

# Install DEB packages (e.g., on Fedora)
ii install deb:firefox

# Install RPM packages (e.g., on Ubuntu)
ii install rpm:google-chrome-stable

# Install from Git releases
ii install git:https://github.com/user/repo
```

### Adding Repositories

```bash
# Add tarball repository
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64' --archive-type tar.gz

# Add DEB repository
ii repo add deb mozilla https://packages.mozilla.org/apt --dist mozilla --component main --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg

# Add RPM repository
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo

# Refresh repository metadata
ii cross refresh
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
ii run code

# Run specific version using slot syntax
ii run code@insiders

# Run specific version using flag
ii run code --slot insiders
```

**Slots** allow you to maintain multiple versions side-by-side:

```bash
# Install different versions in different slots
ii install git:https://github.com/microsoft/vscode --slot stable
ii install git:https://github.com/microsoft/vscode --slot insiders

# Run specific versions
ii run code@stable
ii run code@insiders
```

When you install packages without specifying a slot, they use the `default` slot. Use `--slot` during installation to create named slots for multiple versions.

### Component Installation

Some packages contain multiple binaries (e.g., language runtimes with formatters, linters, package managers). Choose how to install them:

#### Option 1: Auto-Detect (Default)
Let `ii` automatically select the best binary:

```bash
ii install git:https://github.com/nathansandev/tulipscript
# → Links the most important binary (typically the package manager or runtime)
# → Creates: ~/.local/bin/tulipscript
```

#### Option 2: Component Selection
Install a specific binary from the package:

```bash
# Install just the package manager
ii install git:https://github.com/nathansandev/tulipscript --component garden
# → Creates: ~/.local/bin/garden

# Install just the language VM
ii install git:https://github.com/nathansandev/tulipscript --component soilvm
# → Creates: ~/.local/bin/soilvm
```

#### Option 3: Full Toolchain
Install all binaries (useful for language development):

```bash
ii install git:https://github.com/nathansandev/tulipscript --link-all-binaries
# → Links ALL executables from the package
# → Creates: ~/.local/bin/garden
# → Creates: ~/.local/bin/soilvm
# → Creates: ~/.local/bin/tulip-fmt
# → Creates: ~/.local/bin/tulip-lint
# → Plus: ~/.local/bin/tulipscript (points to primary binary)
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

| Distribution  | Package Management | Git Releases | Cross-Install |
| ------------- | :----------------: | :----------: | :-----------: |
| Ubuntu/Debian |         ✓          |      ✓       |    Limited    |
| Fedora/RHEL   |         ✓          |      ✓       |    Limited    |
| Arch Linux    |         ✓          |      ✓       |       ✓       |

## Documentation

For detailed usage information, see the [documentation](docs/):

- [Command Reference](docs/commands.md) - Complete CLI documentation
- [Configuration Guide](docs/configuration.md) - Configuration options
- [Cross-Install Guide](docs/cross-install.md) - Installing packages from other distributions
- [AppImage Workflow](docs/appimage.md) - AppImage package management
- [Git Releases](docs/git-releases.md) - Installing from GitHub/GitLab releases
- [Slots](docs/slots.md) - Version management

## License

[GNU General Public License v3.0](LICENSE)

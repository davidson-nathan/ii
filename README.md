# ii - Package Manager for Linux

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)
[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-linux-lightgrey.svg)](https://github.com/nathansandev/ii)

A unified interface for managing packages across different Linux distributions, written in Rust.

## Installation

**One-line install:**

```bash
curl -fsSL https://raw.githubusercontent.com/nathansandev/ii/main/install.sh | sudo bash
```

**Build from source:**

```bash
git clone https://github.com/nathansandev/ii.git
cd ii
make build
sudo make install
```

## Basic Commands

| Command                      | Description                         |
| ---------------------------- | ----------------------------------- |
| `ii install <pkg>`           | Install package(s)                  |
| `ii install tar:<pkg>`       | Cross-install tarball (short form)  |
| `ii install deb:<pkg>`       | Cross-install DEB (short form)      |
| `ii install rpm:<pkg>`       | Cross-install RPM (short form)      |
| `ii install git:<url>`       | Cross-install from Git (short form) |
| `ii cross install tar:<pkg>` | Cross-install tarball (long form)   |
| `ii cross install deb:<pkg>` | Cross-install DEB (long form)       |
| `ii cross install rpm:<pkg>` | Cross-install RPM (long form)       |
| `ii remove <pkg>`            | Remove package(s)                   |
| `ii update`                  | Update package lists                |
| `ii upgrade`                 | Upgrade installed packages          |
| `ii search <query>`          | Search for packages                 |
| `ii info <pkg>`              | Show package information            |
| `ii history`                 | View operation history              |
| `ii undo <id>`               | Undo an operation                   |
| `ii cache clean`             | Clean cache                         |

## Adding Repositories

Add repositories to enable cross-distro package installation:

| Repository Type | Command | Example |
| --------------- | ------- | ------- |
| **Tarball** | `ii repo add tarball <name> <url> --archive-type <type>` | `ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64' --archive-type tar.gz` |
| **DEB** | `ii repo add deb <name> <url> --dist <dist> --component <comp> --key-url <key>` | `ii repo add deb mozilla https://packages.mozilla.org/apt --dist mozilla --component main --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg` |
| **RPM** | `ii repo add rpm <name> <url>` | `ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo` |

After adding repositories, refresh metadata and install:

```bash
# Refresh repository metadata
ii cross refresh

# Install packages
ii install tar:vscode
ii install deb:firefox
ii install rpm:google-chrome-stable
```

## Features

- **Multi-distribution support** — Debian/Ubuntu, Fedora/RHEL, Arch Linux, openSUSE, Alpine
- **Cross-distro installation** — Install DEB and RPM packages on any distribution
- **Git release installs** — Install directly from GitHub/GitLab release assets
- **Slot-aware installs** — Keep multiple versions side-by-side (e.g., stable/nightly)
- **AppImage workflow** — Install and manage AppImage packages with tracked metadata
- **Repository management** — Add and manage DEB, RPM, and tarball repositories
- **Operation history** — SQLite-based history with undo capability

## Backend Architecture

ii uses pluggable backends to interact with package managers:

### Default CLI Backend (Recommended)

The default backend executes package manager commands through the shell:

- ✅ **No external dependencies** - Works out of the box
- ✅ **Universal compatibility** - Supports all distributions
- ✅ **Easy installation** - No compilation issues
- ✅ **Full feature support** - Access to all package manager features

### Optional Native Library Backends

For performance-critical systems, ii supports native library bindings:

| Backend | Distribution | Library | Build Command |
|---------|--------------|---------|---------------|
| **ALPM** | Arch/Manjaro | libalpm | `./install.sh -f alpm` |
| **DPKG** | Debian/Ubuntu | libdpkg | `./install.sh -f dpkg` |
| **RPM** | Fedora/RHEL | librpm | `./install.sh -f rpm` |
| **Flatpak** | All distros | libflatpak | `./install.sh -f flatpak` |

Native backends provide 1.5-2x performance but require system libraries.

**Example (Arch Linux):**
```bash
# Install system dependencies
sudo pacman -S alpm-devel

# Build with ALPM backend
./install.sh -f alpm
```

For complete backend documentation, see [Backend Architecture](docs/backends.md).

## Supported Distributions

| Distribution  | Native | Git | Cross Install |
| ------------- | :----: | :---: | :-----------: |
| Ubuntu/Debian |   ✓    |   ✓   |       —       |
| Fedora/RHEL   |   ✓    |   ✓   |       —       |
| Arch Linux    |   ✓    |   ✓   |       ✓       |

## Documentation

- [Command Reference](docs/commands.md)
- [Configuration Guide](docs/configuration.md)
- [Git Releases](docs/git-releases.md)
- [Slots](docs/slots.md)
- [AppImage Workflow](docs/appimage.md)

## License

[GNU General Public License v3.0](LICENSE)

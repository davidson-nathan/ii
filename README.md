<div align="center">

# ii: Install It

A universal package manager for Linux.

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)
[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-linux-lightgrey.svg)](https://github.com/nathansandev/ii)

</div>

## Features

- **Native package managers**: apt, pacman, dnf, zypper, apk (CLI backends)
- **Cross-format packages**: DEB, RPM, ZST (fullest support on Arch; see support table)
- **Universal installs**: tarball, AppImage, Flatpak
- **Git releases**: Install from GitHub/GitLab release assets
- **URL installs**: Install archives from a direct URL
- **Version slots**: Multiple versions side by side
- **Operation history**: Track operations; undo/redo for install/remove
- **Parallel downloads**: Up to 16 concurrent downloads

## Why ii

One install path for many sources, without replacing careful packaging:

- **Official sources first**: Unprefixed installs go through the distro package manager (`apt`, `pacman`, `dnf`, `zypper`, `apk`). Defaults stay on signed, distro-maintained packages.
- **One interface, many sources**: When the distro repo is not enough, the same CLI covers git releases, tarballs, AppImages, Flatpak, direct URLs, and (where supported) foreign package formats.
- **Reversible history**: Install and remove operations are recorded so undo/redo works for those flows.
- **Side-by-side versions**: Slots keep multiple versions of the same package without overwriting the default.
- **Arch is the completeness lead**: Native lifecycle works across major distros. **Cross-format** install (foreign DEB/RPM/ZST into the host) is currently complete on Arch. Debian/Ubuntu, Fedora/RHEL, and openSUSE are solid for native packages and universal sources; expanding native cross-repo backends is active roadmap work.

Preferring official repos reduces exposure relative to unvetted one-off downloads. You still must trust the distro, Flatpak remotes, and any third-party repo you add.

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/nathansandev/ii/main/install.sh | sudo bash
```

Or build from source:

```bash
git clone https://github.com/nathansandev/ii.git
cd ii
make build
sudo make install
```

## Usage

### Install

```bash
ii htop                                     # Native package manager
ii deb:firefox                              # DEB repository
ii rpm:google-chrome-stable                 # RPM repository
ii zst:package-name                         # Arch ZST repository
ii tar:vscode                               # Tarball repository
ii git:https://github.com/sharkdp/bat       # GitHub/GitLab release
ii url:https://example.com/app.tar.gz       # Direct URL
ii app:https://example.com/App.AppImage     # AppImage
ii fpk:com.spotify.Client                   # Flatpak
```

### Install options

```bash
ii git:<repo> --version v0.26.1             # Specific version
ii git:<repo> --component garden            # One binary from a multi-binary package
ii git:<repo> --link-all                    # All binaries
ii url:<url> --name myapp                   # Override package name
ii <package> --desktop                      # Create app launcher entry
ii <package> --cli                          # Skip app launcher entry
ii <package> --slot nightly                 # Install into a named slot
```

### Remove and update

```bash
ii remove <package>                         # Remove package
ii remove <package> --all-slots             # Remove all versions
ii update                                   # Update all packages
ii update <package>                         # Update one package
ii update git:                              # Update all git packages
ii                                          # Refresh + update everything
```

### Version slots

```bash
ii git:<repo> --slot v0.60 --version v0.60.0
ii run lazygit                              # Default version
ii run lazygit@v0.60                        # Specific slot
```

### Search and history

```bash
ii search <query>
ii list                                     # All packages
ii list git:                                # Filter by source type
ii list --updates                           # Packages with updates
ii list --slots                             # Show version slots
ii history                                  # Operation history
ii undo                                     # Undo last operation
ii redo                                     # Redo last undone operation
```

### Repositories

```bash
ii repo add deb my-repo <url> --dist jammy --component main --key-url <key>
ii repo add rpm fedora <url> --key-url <key>
ii repo add tarball my-apps <url> --archive-type tar.gz
ii repo list
ii repo remove <name>
ii repo sync                                # Sync config to database
```

### Tar tool management

```bash
ii tar install go --version 1.21.5
ii tar install nodejs --version 20.10.0 --slot lts
ii tar list
ii tar run go --version
ii tar default go 1.21
ii tar cleanup
```

## Source types

Canonical prefixes (empty prefix = refresh+update for that type):

| Prefix   | Example                     | Source                 |
| -------- | --------------------------- | ---------------------- |
| *(none)* | `ii htop`                   | Native package manager |
| `deb:`   | `ii deb:firefox`            | DEB repository         |
| `rpm:`   | `ii rpm:nginx`              | RPM repository         |
| `tar:`   | `ii tar:vscode`             | Tarball repository     |
| `zst:`   | `ii zst:package`            | Arch ZST repository    |
| `git:`   | `ii git:<repo-url>`         | GitHub/GitLab releases |
| `url:`   | `ii url:<file-url>`         | Direct download URL    |
| `app:`   | `ii app:<url>`              | AppImage               |
| `fpk:`   | `ii fpk:com.spotify.Client` | Flatpak                |
| `sys:`   | `ii sys:`                   | Native (update filter) |

`url:` installs from a direct link; bare `url:` is not a bulk update selector.

## Supported distributions

| Distribution  | Native | Cross-format |  Git  | Tarball | AppImage | Flatpak |
| ------------- | :----: | :----------: | :---: | :-----: | :------: | :-----: |
| Ubuntu/Debian |   ✓    | partial\*    |   ✓   |    ✓    |    ✓     |    ✓    |
| Fedora/RHEL   |   ✓    | partial\*    |   ✓   |    ✓    |    ✓     |    ✓    |
| Arch Linux    |   ✓    |      ✓       |   ✓   |    ✓    |    ✓     |    ✓    |
| openSUSE      |   ✓    | partial\*    |   ✓   |    ✓    |    ✓     |    ✓    |
| Alpine        |   ✓    |      ✗       |   ✓   |    ✓    |    ✓     |    ✓    |

\* **Cross-format**: foreign package formats (DEB/RPM/ZST from other ecosystems). Complete on Arch (including PKGBUILD conversion for DEB/RPM). On Debian/Ubuntu, Fedora/RHEL, and openSUSE, same-family packages work through the native manager; full foreign-format / cross-repo backends are incomplete. Details: [backend status](dev/docs/backend-status.md), [features](dev/docs/features.md).

Production package operations use **CLI backends** (shell-out to the system package manager). Optional native library bindings exist but are experimental and not on the default execution path.

## Open limitations

Work in progress, not permanent product cons. Priorities: [roadmap](dev/docs/roadmap.md).

| Area | Current state | Direction |
| ---- | ------------- | --------- |
| **Dependency / library conflicts** | Mixing native, cross-format, and third-party sources can collide on shared libraries and paths. Conflict handling is mostly delegated to the underlying package manager. | Better conflict visibility, clearer rollback, resolution guidance |
| **Cross-format packaging** | Complete on Arch. Other distros: same-family installs only. | Native cross-repo backends for Debian, Ubuntu, and Fedora |
| **Multi-distro depth** | Arch is most complete. Alpine native is partial. openSUSE cross-repo under consideration. | Debian/Ubuntu/Fedora cross-repo first, then openSUSE and deeper Alpine |
| **Search and automation** | Exact search only; no built-in scheduled updates. | Fuzzy/multi-repo search and optional update scheduling |

Claims should match [backend status](dev/docs/backend-status.md) and [features](dev/docs/features.md). If they diverge, prefer those docs and fix this README.

## Documentation

**Reference**

- [Command reference](docs/commands.md)
- [Configuration](docs/configuration.md)
- [Display and themes](docs/display.md)
- [Permissions](docs/permissions.md)
- [Roadmap](dev/docs/roadmap.md)
- [Backend status](dev/docs/backend-status.md)
- [Features status](dev/docs/features.md)

**Guides**

- [Cross-distro installation](docs/guides/cross-install.md)
- [Tarball packages](docs/guides/tarball.md)
- [Git releases](docs/guides/git-releases.md)
- [URL installation](docs/guides/url-install.md)
- [AppImage](docs/guides/appimage.md)
- [Slots and versioning](docs/guides/slots.md)
- [Repository management](docs/guides/repo-management.md)

## License

[GNU General Public License v3.0](LICENSE)

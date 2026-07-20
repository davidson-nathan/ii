# ii: Install It

A universal package manager for Linux.

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)
[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-linux-lightgrey.svg)](https://github.com/nathansandev/ii)

## What is ii

One CLI for many package sources. Official distro packages, DEB/RPM/ZST, GitHub/GitLab releases, tarballs, AppImages, Flatpaks, and direct URLs. All tracked, reversible, and slot-aware.

- **Native packages first**: unprefixed installs use the distro package manager (apt, pacman, dnf, zypper, apk)
- **Universal installs**: `git:`, `url:`, `app:`, `fpk:` prefixes for non-native sources
- **Cross-format install**: DEB, RPM, ZST from other ecosystems (complete on Arch; expanding on other distros)
- **Version slots**: side-by-side versions via `--slot`
- **Undo/redo**: all install and remove operations are recorded and reversible
- **Parallel downloads**: up to 16 concurrent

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

## Quick start

```bash
ii htop                              # Native package manager
ii git:https://github.com/sharkdp/bat  # GitHub release
ii fpk:com.spotify.Client            # Flatpak
ii url:https://example.com/app.tar.gz # Direct URL
ii app:https://example.com/App.AppImage  # AppImage
```

## Source type prefixes

| Prefix   | Example                     | Bulk update |
| -------- | --------------------------- | ----------- |
| *(none)* | `ii htop`                   | `ii sys:`   |
| `git:`   | `ii git:<repo-url>`         | `ii git:`   |
| `url:`   | `ii url:<file-url>`         | (reinstall) |
| `tar:`   | `ii tar:vscode`             | `ii tar:`   |
| `deb:`   | `ii deb:firefox`            | `ii deb:`   |
| `rpm:`   | `ii rpm:nginx`              | `ii rpm:`   |
| `zst:`   | `ii zst:package`            | `ii zst:`   |
| `app:`   | `ii app:<url>`              | `ii app:`   |
| `fpk:`   | `ii fpk:com.spotify.Client` | `ii fpk:`   |

## Supported distributions

| Distribution  | Native | Cross-format |  Git  | URL/Slotted | AppImage | Flatpak |
| ------------- | :----: | :----------: | :---: | :---------: | :------: | :-----: |
| Arch Linux    |   ✓    |      ✓       |   ✓   |      ✓      |    ✓     |    ✓    |
| Ubuntu/Debian |   ✓    | partial\*    |   ✓   |      ✓      |    ✓     |    ✓    |
| Fedora/RHEL   |   ✓    | partial\*    |   ✓   |      ✓      |    ✓     |    ✓    |
| openSUSE      |   ✓    | partial\*    |   ✓   |      ✓      |    ✓     |    ✓    |
| Alpine        |   ✓    |      ✗       |   ✓   |      ✓      |    ✓     |    ✓    |

\* Cross-format (foreign DEB/RPM/ZST) is complete on Arch including PKGBUILD conversion. On Debian/Ubuntu, Fedora/RHEL, and openSUSE, same-family packages install natively; full foreign-format backends are in progress. See [backend status](dev/docs/backend-status.md).

## Common operations

```bash
ii remove <package>               # Remove package
ii remove <package> --all-slots   # Remove all versions
ii update                         # Update all packages
ii update <package>               # Update one package
ii update git:                    # Update all git packages
ii                                # Refresh + update everything
ii search <query>
ii list --updates
ii history                        # Operation log
ii undo                           # Undo last operation
ii redo                           # Redo last undone operation
```

## Slots

```bash
ii git:<repo> --slot nightly --version v0.60.0
ii run lazygit                    # Default slot
ii run lazygit@v0.60              # Named slot
```

## Documentation

- [User docs](docs/README.md): getting started, command reference, configuration, guides
- [Internal docs](dev/docs/): architecture, feature status, roadmap, testing
- [Roadmap](dev/docs/roadmap.md)

## License

[GNU General Public License v3.0](LICENSE)

---

*Claims should match [dev/docs/features.md](dev/docs/features.md) and [dev/docs/backend-status.md](dev/docs/backend-status.md). If they diverge, prefer those docs.*

Last reviewed: 2026-07-20

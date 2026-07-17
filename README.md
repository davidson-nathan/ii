<div align="center">

# ii — Install It

A unified package management interface for Linux.

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](https://www.gnu.org/licenses/gpl-3.0)
[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-linux-lightgrey.svg)](https://github.com/nathansandev/ii)

</div>

## Features

- **Native package managers** — apt, pacman, dnf, zypper, apk (CLI backends)
- **Cross-format packages** — DEB, RPM, ZST (fullest support on Arch; see support table)
- **Universal installs** — tarball, AppImage, Flatpak
- **Git releases** — Install directly from GitHub/GitLab
- **URL installs** — Install any archive from a direct URL
- **Version slots** — Multiple versions side-by-side
- **Operation history** — Track all operations; undo/redo for install/remove
- **Parallel downloads** — Up to 16 concurrent downloads

## Why ii

Practical benefits of a single install path, without treating `ii` as a replacement for careful packaging:

- **Prefer official sources first** — Unprefixed installs go through the distro package manager (`apt`, `pacman`, `dnf`, `zypper`, `apk`). That keeps the default path on signed, distro-maintained packages and shrinks how often you need ad-hoc install scripts or random binaries.
- **One interface, many sources** — When the distro repo is not enough, the same CLI covers git releases, tarballs, AppImages, Flatpak, direct URLs, and (where supported) foreign package formats.
- **History you can reverse** — Install and remove operations are recorded so undo/redo is available for those flows.
- **Side-by-side versions** — Slots let you keep multiple versions of the same package without overwriting the default.
- **Arch is the completeness lead** — Native lifecycle works across major distros; **cross-format** install (foreign DEB/RPM/ZST into the host) is currently complete on Arch. Debian/Ubuntu, Fedora/RHEL, and openSUSE are solid for native packages and universal sources; expanding native cross-repo backends there is active roadmap work.

Security note: preferring official repos reduces exposure relative to unvetted one-off downloads. It does not remove the need to trust the distro, Flatpak remotes, or any third-party repo you add.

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

### Install Packages

```bash
ii htop                                     # Native package manager
ii deb:firefox                              # Cross Install using added DEB repository
ii rpm:google-chrome-stable                 # Cross Install using added RPM repository
ii zst:package-name                         # Cross Install using addedArch ZST repository
ii tar:vscode                               # Using tarball repository
ii git:https://github.com/sharkdp/bat       # GitHub/GitLab release
ii url:https://example.com/app.tar.gz       # Direct URL
ii app:https://example.com/App.AppImage     # AppImage
ii fpk:com.spotify.Client                   # Flatpak
```

### Install Options

```bash
ii git:<repo> --version v0.26.1             # specific version
ii git:<repo> --component garden            # specific binary from multi-binary package
ii git:<repo> --link-all                    # install all binaries
ii url:<url> --name myapp                   # override package name
ii <package> --desktop                      # create app launcher entry
ii <package> --cli                          # skip app launcher entry
ii <package> --slot nightly                 # install into named slot
```

### Remove & Update

```bash
ii remove <package>                         # remove package
ii remove <package> --all-slots             # remove all versions
ii update                                   # update all packages
ii update <package>                         # update specific package
ii update git:                              # update all git packages
ii                                          # refresh + update everything
```

### Version Slots

```bash
ii git:<repo> --slot v0.60 --version v0.60.0
ii run lazygit                              # run default version
ii run lazygit@v0.60                        # run specific slot
```

### Search & History

```bash
ii search <query>
ii list                                     # list all packages
ii list git:                                # filter by source type
ii list --updates                           # packages with updates
ii list --slots                             # show version slots
ii history                                  # operation history
ii undo                                     # undo last operation
ii redo                                     # redo last undone operation
```

### Repositories

```bash
ii repo add deb my-repo <url> --dist jammy --component main --key-url <key>
ii repo add rpm fedora <url> --key-url <key>
ii repo add tarball my-apps <url> --archive-type tar.gz
ii repo list
ii repo remove <name>
ii repo sync                                # sync config → database
```

### Tar Tool Management

```bash
ii tar install go --version 1.21.5          # install tool version
ii tar install nodejs --version 20.10.0 --slot lts
ii tar list                                 # list installed tools
ii tar run go --version                     # run tool
ii tar default go 1.21                      # set default slot
ii tar cleanup                              # remove orphaned artifacts
```

## Source Types

| Prefix   | Example                     | Install from           |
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

## Supported Distributions

| Distribution  | Native | Cross-format |  Git  | Tarball | AppImage | Flatpak |
| ------------- | :----: | :----------: | :---: | :-----: | :------: | :-----: |
| Ubuntu/Debian |   ✓    | partial\*    |   ✓   |    ✓    |    ✓     |    ✓    |
| Fedora/RHEL   |   ✓    | partial\*    |   ✓   |    ✓    |    ✓     |    ✓    |
| Arch Linux    |   ✓    |      ✓       |   ✓   |    ✓    |    ✓     |    ✓    |
| openSUSE      |   ✓    | partial\*    |   ✓   |    ✓    |    ✓     |    ✓    |
| Alpine        |   ✓    |      ✗       |   ✓   |    ✓    |    ✓     |    ✓    |

\* **Cross-format** means installing foreign package formats (DEB/RPM/ZST from other ecosystems). On Arch this is implemented (including PKGBUILD conversion for DEB/RPM). On Debian/Ubuntu, Fedora/RHEL, and openSUSE, same-family packages work through the native manager; full foreign-format / cross-repo backends are still incomplete. Details: [backend status](dev/docs/backend-status.md), [features](dev/docs/features.md).

Production package operations use **CLI backends** (shell-out to the system package manager). Optional native library bindings exist but are experimental and not on the default execution path.

## Problems to solve

Open limitations framed as work in progress (not permanent product cons). See the [roadmap](dev/docs/roadmap.md) for priorities.

| Area | Current state | Direction |
| ---- | ------------- | --------- |
| **Dependency / library conflicts** | Mixing native, cross-format, and third-party sources can still collide on shared libraries and paths. Conflict handling is mostly delegated to the underlying package manager. | Better conflict visibility, clearer rollback, and resolution guidance ([near-term error handling](dev/docs/roadmap.md#improved-error-handling)). |
| **Cross-format packaging** | Complete on Arch. Other distros: same-family installs only; foreign formats lack a full native cross-repo path. | Native cross-repo backends for Debian, Ubuntu, and Fedora without conversion-only stubs ([cross-distribution expansion](dev/docs/roadmap.md#cross-distribution-expansion)). |
| **Multi-distro depth** | Arch is the most complete backend. Alpine native support is partial. openSUSE cross-repo is under consideration. | Prioritize Debian/Ubuntu/Fedora cross-repo, then evaluate openSUSE and deeper Alpine integration. |
| **Search & automation** | Exact search only; no built-in scheduled updates. | Fuzzy/multi-repo search and optional update scheduling are roadmap items. |

Claims above should match [backend status](dev/docs/backend-status.md) and [features](dev/docs/features.md). If they diverge, prefer those docs and file a docs fix.

## Documentation

**Reference**

- [Command Reference](docs/commands.md) — Complete CLI documentation
- [Configuration](docs/configuration.md) — Config files, env vars, directory structure
- [Display & Themes](docs/display.md) — Themes, animations, spinner config
- [Permissions](docs/permissions.md) — sudo requirements, user vs system mode
- [Roadmap](dev/docs/roadmap.md) — Near-term goals and open limitations
- [Backend status](dev/docs/backend-status.md) — CLI vs experimental native backends
- [Features status](dev/docs/features.md) — Implementation matrix by source and distro

**Guides**

- [Cross-Distro Installation](docs/guides/cross-install.md) — DEB/RPM/ZST packages
- [Tarball Packages](docs/guides/tarball.md) — Tarball repos & language toolchains
- [Git Releases](docs/guides/git-releases.md) — GitHub/GitLab release assets
- [URL Installation](docs/guides/url-install.md) — Direct download installs
- [AppImage](docs/guides/appimage.md) — AppImage package management
- [Slots & Versioning](docs/guides/slots.md) — Multiple versions side-by-side
- [Repository Management](docs/guides/repo-management.md) — Adding, syncing, managing repos

## License

[GNU General Public License v3.0](LICENSE)

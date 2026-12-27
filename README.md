# ii: Install It

A unified package management CLI for Linux. Install and manage native packages, Git releases, Flatpaks, AppImages, and more with one command.

![Linux](https://img.shields.io/badge/platform-Linux-lightgrey)
![Rust](https://img.shields.io/badge/rust-1.101%2B-orange)

## Install

Download the installer from the latest release, review it, then run it.

```bash
curl -fsSL -o install.sh https://github.com/nathansandev/ii/releases/latest/download/install.sh
bash install.sh
ii --version
```

The installer checks release archive checksums and verifies the signed checksum file when Cosign is available. See the [installation guide](docs/getting-started.md) for details.

To build from source, install the Rust toolchain specified in `rust-toolchain.toml`, then run:

```bash
git clone https://github.com/nathansandev/ii.git
cd ii
cargo build --release --locked
./target/release/ii --version
```

## Quick start

```bash
ii htop                                       # Native package
ii git:https://github.com/davidson-nathan/cfx # GitHub release
ii fpk:com.spotify.Client                     # Flatpak
ii app:https://example.com/App.AppImage        # AppImage
```

The [CFX](https://github.com/davidson-nathan/cfx) example installs from its GitHub release. CFX provides tools for reading and editing configuration files.

Native package operations require root privileges. Git releases, AppImages, and Flatpaks default to user-local installs. Use `sudo ii install htop` for a native package if needed.

## Common commands

| Task | Command |
| --- | --- |
| Search for packages | `ii search <query>` |
| List installed packages | `ii list` |
| Check for updates | `ii update --all --check` |
| Update native packages | `sudo ii update` |
| Update all sources | `sudo ii update --all` |
| Remove a package | `ii remove <package>` |
| View operation history | `ii history` |
| Undo or redo an operation | `ii undo` / `ii redo` |
| Show help | `ii --help` |

## Package sources

| Source | Example |
| --- | --- |
| Native package manager | `ii htop` |
| GitHub or GitLab release | `ii git:https://github.com/davidson-nathan/cfx` |
| Flatpak | `ii fpk:com.spotify.Client` |
| AppImage | `ii app:<url>` |
| Direct download | `ii url:<url>` |
| Tarball repository | `ii tar:<package>` |
| DEB, RPM, or ZST | `ii deb:<package>`, `ii rpm:<package>`, `ii zst:<package>` |

Native packages use the host's apt, pacman, dnf, zypper, or apk manager. Cross-format support varies by distribution. See the [cross-distro guide](docs/guides/cross-install.md) for details.

## Side-by-side versions

Use slots to keep multiple versions of a supported package.

```bash
ii git:https://github.com/davidson-nathan/cfx --slot stable --version v0.1.0
ii run cfx@stable
ii list --slots
```

## Documentation

- [Getting started](docs/getting-started.md)
- [Command reference](docs/reference/commands.md)
- [Configuration](docs/reference/configuration.md)
- [Permissions](docs/reference/permissions.md)
- [All guides](docs/README.md)

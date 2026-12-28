# ii: Install It

A unified package management CLI for Linux. Install and manage native packages,
Git releases, Flatpaks, AppImages, and more.

![Linux](https://img.shields.io/badge/platform-Linux-lightgrey)
![Rust](https://img.shields.io/badge/rust-1.101%2B-orange)

## Install

For a personal install, run without sudo

```bash
curl -fsSL https://raw.githubusercontent.com/davidson-nathan/ii/main/install.sh | bash -s -- --install-dir "$HOME/.local/bin"
```

For a system-wide install, including use with `sudo ii`, run

```bash
curl -fsSL https://raw.githubusercontent.com/davidson-nathan/ii/main/install.sh | sudo bash
```

For user-local installs, the installer adds the directory to the startup files
for Bash, Zsh, or Fish only when it is missing from PATH. If it adds the
directory, open a new terminal when prompted. Check with `ii --version`.

**Warning:** System package management and other system-wide operations require
sudo. Install ii system-wide to use `sudo ii`.

### Build from source

Install the Rust toolchain specified in `rust-toolchain.toml`, a C compiler,
Make, Perl, and libclang development files. OpenSSL is built from source and
linked statically. On Debian/Ubuntu, install `build-essential perl libclang-dev`.
On Fedora, install `gcc make perl-core clang-devel`.
Then run

```bash
git clone https://github.com/davidson-nathan/ii.git
cd ii
cargo build --release --locked
./target/release/ii --version
```

## Quick start

```bash
sudo ii install htop                            # Native package
ii fpk:com.spotify.Client                       # User Flatpak
ii git:https://github.com/davidson-nathan/cfx   # Git release
```

The Git example selects a release asset for the host. If no matching checksum
or asset digest is available, supply a trusted SHA-256 digest with `--checksum`. See
[Signing and verification](docs/signing-keys.md).

Native package installations and updates require root privileges. Git releases,
AppImages, and Flatpaks normally install for the current user. See
[Permissions](docs/reference/permissions.md) for mode selection.

## Common commands

| Task | Command |
| --- | --- |
| Search for packages | `ii search <query>` |
| List installed packages | `ii list` |
| Show user/system feature support | `ii features` |
| Check for updates | `ii update --all --check` |
| Update native packages | `sudo ii update` |
| Update all sources | `ii update --all` |
| Remove a user-local package | `ii remove <package>` |
| View operation history | `ii history` |
| Undo or redo an operation | `ii undo` / `ii redo` |
| Show help | `ii --help` |

Run `ii update --all` as your normal user to include user-local packages and
standalone ii installations. Native package commands request sudo when needed.

`ii features --json` prints the scope matrix and compiled feature flags as JSON.
Scope support depends on the available distribution tools and providers.

## Package sources

| Source | Example |
| --- | --- |
| Native package manager | `sudo ii install htop` |
| Git release | `ii git:<release-repository-url>` |
| GitHub release | `ii github:owner/repo` |
| GitLab release | `ii gitlab:group/repo` |
| Flatpak | `ii fpk:com.spotify.Client` |
| AppImage | `ii app:<url> --checksum <sha256>` |
| Direct download | `ii url:<url> --checksum <sha256>` |
| Tarball repository | `ii tar:<package>` |
| DEB, RPM, or ZST | `sudo ii deb:<package>`, `sudo ii rpm:<package>`, `sudo ii zst:<package>` |

Replace angle-bracketed placeholders with real values. Native packages use the
host's apt, pacman, dnf, zypper, or apk manager. Cross-format support varies by
distribution. See the [cross-distro guide](docs/guides/cross-install.md).

## Side-by-side versions

Use slots to keep multiple versions of a supported package. This example
requires the named release and its checksum to be available.

```bash
ii git:https://github.com/davidson-nathan/termage
ii git:https://github.com/davidson-nathan/termage --slot v0.3.1 --version v0.3.1
ii run termage@v0.3.1
ii list --slots
```

See [Slots and versioning](docs/guides/slots.md) for supported sources.

## Documentation

- [Getting started](docs/getting-started.md)
- [Command reference](docs/reference/commands.md)
- [Configuration](docs/reference/configuration.md)
- [Permissions](docs/reference/permissions.md)
- [All guides](docs/README.md)

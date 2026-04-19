# Cross-Install Guide for Arch Linux

This guide covers cross-distro package installation on Arch Linux using `ii`, supporting tarballs, DEB packages, and RPM repositories.

## Getting Started

### Installing Packages

Install packages from configured cross-distro repositories using the `ii install` command with a type prefix. Both syntaxes are equivalent; use the short form for brevity or the explicit form for clarity:

```bash
# Short syntax (recommended)
ii install tar:vscode
ii install rpm:google-chrome-stable
ii install deb:firefox

# Explicit syntax (also works)
ii cross install tar:vscode
ii cross install rpm:google-chrome-stable
ii cross install deb:firefox
```

### Direct File Installation

Install local or remote `.deb` and `.rpm` files directly:

```bash
# Local files
ii install ./package.deb
ii install ./package.rpm

# From URLs
ii install 'https://example.com/package.deb'
ii install 'https://example.com/package.rpm'
```

### Adding Repositories

Configure external package repositories:

```bash
# Add tarball repository
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64' --archive-type tar.gz

# Add RPM repository (auto-parses .repo files for baseurl and gpgkey)
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo

# Add DEB repository
ii repo add deb mozilla https://packages.mozilla.org/apt --dist jammy --component main --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg
```

## Path and Desktop Behavior

### Tarball Installs (`ii install tar:<name>`)

Tarballs are extracted and wired up with launchers automatically:

| Context | App Directory | Launcher | Desktop Entry |
|---------|--------------|----------|---------------|
| User (non-root) | `~/.local/share/ii/apps/<package>` | `~/.local/bin/<package>` | `~/.local/share/applications/<package>.desktop` |
| Root | `/opt/ii/apps/<package>` | `/usr/local/bin/<package>` | `/usr/local/share/applications/<package>.desktop` |

**Note:** Ensure `~/.local/bin` is in your `PATH` for user installations.

### DEB/RPM Installs on Arch (`ii install deb:...` / `rpm:...`)

When installing DEB or RPM packages on Arch:

1. The package is converted using `debtap` to an Arch package (`.pkg.tar`)
2. Installed via `pacman -U`
3. File paths and desktop entries come from the package itself

**Note:** DEB/RPM desktop entry customizations are scaffolded but not fully implemented yet.

## Prerequisites

Install these required tools on Arch:

```bash
# For cross-repo installs
sudo pacman -S base-devel pacman sudo

# For direct .deb/.rpm file conversion
sudo pacman -S debtap
```

## Usage Examples

### Example 1: VS Code from Tarball

```bash
# Add the VS Code tarball repository
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64' --archive-type tar.gz

# Refresh repository metadata
ii cross refresh

# Install VS Code
ii install tar:vscode  # or: ii cross install tar:vscode

# Verify the launcher is available
command -v code
ii cross list
```

**Tip:** `ii` infers the package name from tarball metadata. The final launcher may differ from the repo name (e.g., `code` instead of `vscode`).

### Example 2: Google Chrome from RPM Repository

```bash
# Add the Google Chrome RPM repository
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo

# If key auto-detection fails, find the gpgkey in the .repo file
curl -fsSL https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo | rg '^gpgkey='

# Then add with explicit key URL
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo --key-url '<gpgkey-url>'

# Refresh and install
ii cross refresh
ii install rpm:google-chrome-stable  # or: ii cross install rpm:google-chrome-stable
```

### Example 3: Firefox from APT Repository

```bash
# Add Mozilla's APT repository
ii repo add deb mozilla https://packages.mozilla.org/apt --dist mozilla --component main --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg

# Optionally verify the key fingerprint
gpg --show-keys --with-fingerprint ~/.config/ii/keyrings/mozilla.gpg

# Refresh and install
ii cross refresh
ii install deb:firefox  # or: ii cross install deb:firefox
```

## Slot Management

Use slots to install multiple versions of the same package:

| Command | Use Case |
|---------|----------|
| `ii install tar:package` | Default slot (one version) |
| `ii install git:https://github.com/... --slot nightly` | Git releases (tar/AppImage only) |
| `ii tar install package --slot 1.0` | Tar-managed toolchains |

**Slot limitations:**
- DEB/RPM packages: Slots are not supported, use default behavior only
- Git tar/AppImage releases: Full slot support

Examples:

```bash
# Install multiple versions via git
ii install git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii run lazygit@v0.60

# Remove all versions
ii remove lazygit --all-slots
```

## Troubleshooting

**Binary not found after tarball install:**
- Ensure `~/.local/bin` is in your `PATH`

**Desktop icon missing:**
- Check the desktop file path in the table above
- For DEB/RPM: verify the package includes a `.desktop` file

**Repository key detection failed:**
- Re-add the repository with explicit `--key-url`

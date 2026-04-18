# Cross-Install Comprehensive Guide

This guide provides comprehensive documentation for installing packages from foreign package formats (DEB, RPM, tarballs) on any Linux distribution using `ii`. This feature enables you to install packages from different Linux distributions regardless of your system's native package manager.

## Overview

Cross-install allows you to install packages in formats different from your system's native package manager:

| Package Type | Format | Typical Distributions |
|-------------|--------|---------------------|
| `deb` | `.deb` | Debian, Ubuntu, Mint |
| `rpm` | `.rpm` | Fedora, RHEL, SUSE |
| `tar` | `.tar.gz`, `.tar.xz` | Universal (any distribution) |

You can install using either the long or short syntax; both are equivalent:

```bash
# Short syntax (recommended)
ii install deb:package-name
ii install rpm:package-name
ii install tar:package-name

# Long syntax
ii cross install deb:package-name
ii cross install rpm:package-name
ii cross install tar:package-name
```

## Prerequisites

Before using cross-install, ensure you have the required tools installed:

```bash
# For all cross-install operations
sudo ii run pacman -S base-devel bsdtar

# For DEB conversions (Arch-based)
sudo ii run pacman -S debtap

# For RPM conversions (Arch-based)
sudo ii run pacman -S debtap
```

## Working with Repositories

Cross-install uses repositories configured in `ii`. You need to add a repository before installing packages from it.

### Adding a Tarball Repository

Tarball repositories provide pre-built binaries in archive format (typically `.tar.gz` or `.tar.xz`).

```bash
# Add a tarball repository
ii repo add tarball <name> <url> --archive-type <type>
```

**Example: VS Code**

```bash
# Add VS Code tarball repository
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64' --archive-type tar.gz

# Refresh repository metadata
ii cross refresh

# Install VS Code (both syntaxes work)
ii install tar:vscode
# or
ii cross install tar:vscode
```

The VS Code tarball is hosted at a permanent URL that always points to the latest stable version. When you refresh, `ii` detects the latest available version automatically.

### Adding an RPM Repository

RPM repositories host Red Hat/Fedora package files. When adding an RPM repository, `ii` can parse standard `.repo` files to extract the base URL and GPG key location.

```bash
# Add RPM repository from .repo file
ii repo add rpm <name> <url>

# Or add with explicit GPG key
ii repo add rpm <name> <url> --key-url <gpg-key-url>
```

**Example: Google Chrome**

```bash
# Add Google Chrome RPM repository (ii parses the .repo file automatically)
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo

# If key auto-detection fails, find the GPG key manually
curl -fsSL https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo | grep '^gpgkey='

# Then add with explicit key URL if needed
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo --key-url '<gpgkey-url>'

# Refresh repository metadata
ii cross refresh

# Install Google Chrome (both syntaxes work)
ii install rpm:google-chrome-stable
# or
ii cross install rpm:google-chrome-stable
```

The Google Chrome repository contains the `google-chrome-stable` package for Fedora/RHEL-based systems. On Arch Linux, `ii` converts the RPM to an Arch package using `debtap` and installs it via `pacman`.

### Adding a DEB Repository

DEB repositories host Debian/Ubuntu package files.

```bash
# Add DEB repository
ii repo add deb <name> <url> --dist <distribution> --component <component> --key-url <key-url>
```

**Example: Firefox (Mozilla APT Repository)**

```bash
# Add Mozilla's APT repository
ii repo add deb mozilla https://packages.mozilla.org/apt --dist mozilla --component main --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg

# Optionally verify the key fingerprint
gpg --show-keys --with-fingerprint ~/.config/ii/keyrings/mozilla.gpg
# Expected fingerprint: 35BAA0B33E9EB396F59CA838C0BA5CE6DC6315A3

# Refresh repository metadata
ii cross refresh

# Install Firefox (both syntaxes work)
ii install deb:firefox
# or
ii cross install deb:firefox
```

## Installation Paths

### Tarball Installs

Tarballs are extracted to designated directories with launchers and desktop entries created automatically:

| Context | App Directory | Launcher | Desktop Entry |
|---------|--------------|----------|---------------|
| User (non-root) | `~/.local/share/ii/apps/<package>` | `~/.local/bin/<package>` | `~/.local/share/applications/<package>.desktop` |
| Root/System | `/opt/ii/apps/<package>` | `/usr/local/bin/<package>` | `/usr/local/share/applications/<package>.desktop` |

**Note:** Ensure `~/.local/bin` is in your `PATH` for user installations.

### DEB/RPM Installs

When installing DEB or RPM packages:

1. The package is converted to the native format (e.g., using `debtap` on Arch)
2. Installed via the native package manager
3. File paths and desktop entries come from the package itself

## Real-World Examples

### Example 1: Installing VS Code (Tarball)

VS Code provides a universal tarball that works on any Linux distribution.

**Step 1: Add the repository**

```bash
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64' --archive-type tar.gz
```

**Step 2: Refresh metadata**

```bash
ii cross refresh
```

**Step 3: Install the package**

```bash
# Short syntax
ii install tar:vscode

# Long syntax
ii cross install tar:vscode
```

**Step 4: Verify installation**

```bash
# Check the launcher is available
command -v code

# List installed cross-packages
ii cross list
```

VS Code uses a permanent download URL that always points to the latest stable version. The package name is inferred from the tarball metadata.

### Example 2: Installing Google Chrome (RPM)

Google Chrome provides an RPM repository for Fedora/RHEL-based distributions.

**Step 1: Add the repository**

```bash
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo
```

If the automatic key detection fails:

```bash
# Find the GPG key in the .repo file
curl -fsSL https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo | grep '^gpgkey='

# Add with explicit key URL
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo --key-url 'https://dl.google.com/linux/linux_signing_key.pub'
```

**Step 2: Refresh metadata**

```bash
ii cross refresh
```

**Step 3: Install the package**

```bash
# Short syntax
ii install rpm:google-chrome-stable

# Long syntax
ii cross install rpm:google-chrome-stable
```

**Step 4: Launch Google Chrome**

```bash
google-chrome
```

### Example 3: Installing Firefox (DEB)

Mozilla provides an APT repository for Debian-based distributions.

**Step 1: Add the repository**

```bash
ii repo add deb mozilla https://packages.mozilla.org/apt --dist mozilla --component main --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg
```

**Step 2: Verify the GPG key (recommended)**

```bash
gpg --show-keys --with-fingerprint ~/.config/ii/keyrings/mozilla.gpg
```

Expected fingerprint: `35BAA0B33E9EB396F59CA838C0BA5CE6DC6315A3`

**Step 3: Refresh metadata**

```bash
ii cross refresh
```

**Step 4: Install the package**

```bash
# Short syntax
ii install deb:firefox

# Long syntax
ii cross install deb:firefox
```

**Optional: Install a language pack**

```bash
# Install French Firefox
ii run apt-get install firefox-l10n-fr
```

## Direct File Installation

You can also install local or remote package files directly without adding a repository:

```bash
# Install local .deb file
ii install ./package.deb

# Install local .rpm file
ii install ./package.rpm

# Install from URL
ii install 'https://example.com/package.deb'
ii install 'https://example.com/package.rpm'
```

## Git Release Installation

`ii` also supports installing directly from GitHub/GitLab releases:

```bash
# Install latest release from GitHub
ii install git:https://github.com/owner/repo

# Install specific version
ii install git:https://github.com/owner/repo --version v1.2.3

# Include prereleases
ii install git:https://github.com/owner/repo --prerelease

# Use specific asset
ii install git:https://github.com/owner/repo --asset "asset-name.tar.gz"
```

## Slot Management

Slots allow you to install multiple versions of the same package:

```bash
# Install default version
ii install tar:vscode

# Install specific version in a named slot
ii install git:https://github.com/neovim/neovim --slot nightly

# Run a specific slot
ii run package@slot-name
```

**Slot limitations:**
- DEB/RPM packages: Slots are not supported
- Git tar/AppImage releases: Full slot support

## App Customization

`ii` supports per-package customization through configuration files in `apps.d/`. This allows you to customize the display name, desktop entry, and run post-installation scripts.

### Configuration File Location

| Context | Config Directory |
|---------|-----------------|
| User | `~/.config/ii/apps.d/` |
| System | `/etc/ii/apps.d/` |

### Configuration File Format

Create a `.conf` file in the apps.d directory with the package name (e.g., `vscode.conf`):

```toml
# apps.d/vscode.conf

# Package name (must match the installed package name)
package_name = "vscode"

# Custom display name for desktop entries and menus
custom_name = "VS Code"

# Path to custom desktop entry file (optional)
# If not specified, ii generates a default desktop entry
custom_desktop = "/path/to/custom.desktop"

# Post-installation hook (optional)
[post_hook]
type = "post"
script_path = "/path/to/hook-script.sh"
enabled = true
```

### Custom Name

The `custom_name` option changes how the package appears in desktop menus and launchers:

```toml
package_name = "code"
custom_name = "VS Code Insider"  # Shows as "VS Code Insider" in menus
```

### Custom Desktop File

Use `custom_desktop` to provide your own `.desktop` file instead of the auto-generated one:

```toml
package_name = "vscode"
custom_desktop = "/home/user/my-custom-vscode.desktop"
```

### Post-Install Hooks

Post-install hooks run after the package is extracted. This is useful for:

- Setting chrome-sandbox permissions for Electron/Chromium apps
- Creating additional symlinks
- Running setup scripts

#### Example: Chrome-Sandbox Permission Fix

For Electron/Chromium applications like VS Code, the `chrome-sandbox` binary requires special permissions:

```bash
# Create the hook script
cat > ~/.local/bin/vscode-post-install.sh << 'EOF'
#!/bin/bash
# Post-install hook for VS Code - fix chrome-sandbox permissions

INSTALL_DIR="$II_INSTALL_DIR"

# Find and fix chrome-sandbox
SANDBOX=$(find "$INSTALL_DIR" -name "chrome-sandbox" -o -name "chrome-sandbox-bin" 2>/dev/null | head -n1)

if [ -n "$SANDBOX" ] && [ -f "$SANDBOX" ]; then
    echo "Fixing chrome-sandbox permissions..."
    sudo chown root:root "$SANDBOX"
    sudo chmod 4755 "$SANDBOX"
    echo "chrome-sandbox permissions fixed."
fi
EOF

chmod +x ~/.local/bin/vscode-post-install.sh
```

Now create the configuration file:

```toml
# ~/.config/ii/apps.d/vscode.conf
package_name = "vscode"

[post_hook]
type = "post"
script_path = "~/.local/bin/vscode-post-install.sh"
enabled = true
```

The hook receives these environment variables:
- `II_INSTALL_DIR` - The installation directory
- `II_HOOK_TYPE` - Either "pre" or "post"

#### Example: Custom Symlinks

```bash
# Create the hook script
cat > ~/.local/bin/firefox-post-install.sh << 'EOF'
#!/bin/bash
# Post-install hook for Firefox - create symlinks

INSTALL_DIR="$II_INSTALL_DIR"

# Create symlink to firefox binary
sudo ln -sf "$INSTALL_DIR/firefox" /usr/local/bin/firefox
EOF

chmod +x ~/.local/bin/firefox-post-install.sh
```

```toml
# ~/.config/ii/apps.d/firefox.conf
package_name = "firefox"

[post_hook]
type = "post"
script_path = "~/.local/bin/firefox-post-install.sh"
enabled = true
```

### Automatic chrome-sandbox Fix

**Note:** `ii` automatically detects Chromium/Electron applications and prompts you to fix the chrome-sandbox permissions during installation. You can still use a post-hook for custom handling or if you want it to happen automatically without prompts.

## Removing Cross-Installed Packages

```bash
# Remove tarball package
ii remove tar:package-name

# Remove DEB/RPM package
ii remove deb:package-name
ii remove rpm:package-name
```

## Troubleshooting

### Binary not found after tarball install

- Ensure `~/.local/bin` is in your `PATH`
- Check the launcher location: `ls -la ~/.local/bin/`

### Desktop icon missing

- Check the desktop file path
- For DEB/RPM: verify the package includes a `.desktop` file

### Repository key detection failed

- Re-add the repository with explicit `--key-url`
- Manually verify the GPG key fingerprint

### DEB/RPM installation fails

- Ensure you have root privileges (use `sudo`)
- Check that `debtap` is installed (Arch-based)

## Quick Reference

| Action | Command |
|--------|---------|
| Install tarball | `ii install tar:<name>` or `ii cross install tar:<name>` |
| Install DEB | `ii install deb:<name>` or `ii cross install deb:<name>` |
| Install RPM | `ii install rpm:<name>` or `ii cross install rpm:<name>` |
| Install from Git | `ii install git:<url>` |
| Add tarball repo | `ii repo add tarball <name> <url> --archive-type tar.gz` |
| Add DEB repo | `ii repo add deb <name> <url> --dist <dist> --component <comp> --key-url <key>` |
| Add RPM repo | `ii repo add rpm <name> <url>` |
| Refresh repos | `ii cross refresh` |
| List packages | `ii cross list` |
| Remove package | `ii remove <type>:<name>` |

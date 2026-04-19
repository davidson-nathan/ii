# Tarball Installation Guide

This guide covers installing tarball packages (`.tar.gz`, `.tar.xz`, `.tar.bz2`) on any Linux distribution using `ii`. Tarball packages are universal and work on any distribution, making them ideal for applications that don't provide distro-specific packages.

## Overview

Tarball packages contain pre-compiled binaries archived in tar format. They are distribution-agnostic and can be installed on any Linux system.

| Archive Type | Extension | Compression |
|--------------|-----------|-------------|
| Gzip tarball | `.tar.gz` | gzip |
| XZ tarball | `.tar.xz` | xz |
| Bzip2 tarball | `.tar.bz2` | bzip2 |

## Installation Syntax

```bash
# Short syntax (recommended)
ii install tar:package-name

# Long syntax
ii cross install tar:package-name
```

## Adding Tarball Repositories

Tarball repositories provide pre-built binaries in archive format.

```bash
# Add a tarball repository
ii repo add tarball <name> <url> --archive-type <type>
```

### Repository Options

| Option | Description | Required |
|--------|-------------|----------|
| `<name>` | Repository identifier | Yes |
| `<url>` | URL to the tarball (can include version variables) | Yes |
| `--archive-type` | Archive type: `tar.gz`, `tar.xz`, `tar.bz2` | Yes |
| `--latest-version-url` | URL to check for latest version | Optional |

## Real-World Examples

### Example 1: Installing VS Code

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

# List installed tarball packages
ii cross list

# Run VS Code
code
```

VS Code uses a permanent download URL that always points to the latest stable version. The package name is inferred from the tarball metadata.

### Example 2: Installing Specific Version

For repositories that support version detection:

```bash
# Refresh to get available versions
ii cross refresh

# Install specific version (if repository supports it)
ii install tar:vscode --version 1.85.0
```

### Example 3: Installing Custom Tarball

You can also install tarballs from any URL without adding a repository:

```bash
# Install from direct URL
ii install 'https://example.com/app-1.0.0.tar.gz'

# Install local file
ii install ./app-1.0.0.tar.gz
```

## Installation Paths

Tarballs are extracted to designated directories with launchers and desktop entries created automatically:

| Context | App Directory | Launcher | Desktop Entry |
|---------|--------------|----------|---------------|
| User (non-root) | `~/.local/share/ii/apps/<package>` | `~/.local/bin/<package>` | `~/.local/share/applications/<package>.desktop` |
| Root/System | `/opt/ii/apps/<package>` | `/usr/local/bin/<package>` | `/usr/local/share/applications/<package>.desktop` |

**Note:** Ensure `~/.local/bin` is in your `PATH` for user installations.

## Slot Management

Tarball packages support slots for version management:

```bash
# Install default version
ii install tar:bat

# Install specific version in a named slot (via git releases)
ii install git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0

# Run a specific slot
ii run lazygit@v0.60

# List all installed versions
ii run lazygit --list-slots
```

This is particularly useful for:
- Beta/nightly builds
- Multiple major versions
- Testing new releases

## Component Installation

Some tarball packages contain multiple binaries (e.g., language runtimes with formatters, linters, package managers).

### Option 1: Auto-Detect (Default)

Let `ii` automatically select the best binary:

```bash
ii install git:https://github.com/nathansandev/tulipscript
# → Links the most important binary (typically the package manager or runtime)
# → Creates: ~/.local/bin/tulipscript
```

### Option 2: Component Selection

Install a specific binary from the package:

```bash
# Install just the package manager
ii install git:https://github.com/nathansandev/tulipscript --component garden
# → Creates: ~/.local/bin/garden

# Install just the language VM
ii install git:https://github.com/nathansandev/tulipscript --component soilvm
# → Creates: ~/.local/bin/soilvm
```

### Option 3: Full Toolchain

Install all binaries (useful for language development):

```bash
ii install git:https://github.com/nathansandev/tulipscript --link-all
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

## Desktop Integration

Tarball installations can automatically create desktop entries for GUI applications:

```bash
# Always create desktop entry
ii install tar:vscode --desktop

# Never create desktop entry (CLI-only)
ii install tar:vscode --cli

# Ask interactively (default)
ii install tar:vscode
```

Desktop entries are added to:
- **User installs**: `~/.local/share/applications/`
- **System installs**: `/usr/local/share/applications/`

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

# Path to custom desktop entry file
# If not specified, ii will generate one automatically
custom_desktop = "/path/to/custom.desktop"

# Post-installation hook (executed in the install directory)
# This runs after the package is extracted and binaries are linked
post_hook = """
#!/bin/bash
# Example: Register file associations
xdg-mime default vscode.desktop text/plain
"""
```

### Example: Customizing VS Code

```bash
# Create custom config
cat > ~/.config/ii/apps.d/vscode.conf << 'EOF'
package_name = "vscode"
custom_name = "Visual Studio Code"

post_hook = """
#!/bin/bash
# Install VS Code extensions for the current user
code --install-extension ms-python.python
code --install-extension ms-vscode.cpptools
"""
EOF

# Reinstall to apply customizations
ii install tar:vscode --reinstall
```

## Updating Tarball Packages

```bash
# Check for updates
ii install tar:vscode --check-update

# Update to latest version
ii install tar:vscode --update

# Or simply reinstall (automatically fetches latest)
ii install tar:vscode
```

## Removing Tarball Packages

```bash
# Remove package
ii remove vscode

# Remove specific slot
ii remove vscode@insiders

# Remove all slots
ii remove vscode --all-slots
```

## Repository Management

### List Repositories

```bash
ii repo list
```

### Remove a Repository

```bash
ii repo remove vscode
```

### Refresh All Repositories

```bash
ii cross refresh
```

## Troubleshooting

### Binary Not Found

If the launcher is created but the binary doesn't work:

```bash
# Check what binary the launcher points to
cat ~/.local/bin/vscode

# Verify the binary exists
ls -la ~/.local/share/ii/apps/vscode/

# Check permissions
chmod +x ~/.local/share/ii/apps/vscode/binary-name
```

### Desktop Entry Not Showing

If the application doesn't appear in your menu:

```bash
# Verify desktop entry exists
ls -la ~/.local/share/applications/vscode.desktop

# Check desktop entry format
desktop-file-validate ~/.local/share/applications/vscode.desktop

# Update desktop database
update-desktop-database ~/.local/share/applications/
```

### Permission Errors

If you get permission errors:

```bash
# For user installs, ensure directories are writable
mkdir -p ~/.local/share/ii/apps
mkdir -p ~/.local/bin
mkdir -p ~/.local/share/applications

# For system installs, use sudo
sudo ii install tar:vscode
```

## Advanced: Creating Your Own Tarball Repository

You can create your own tarball repository for self-hosted applications:

```bash
# Create a simple HTTP server with tarballs
mkdir -p /srv/tarball-repo
cp myapp-1.0.0.tar.gz /srv/tarball-repo/

# Add to ii
ii repo add tarball myapp 'http://myserver.com/myapp-1.0.0.tar.gz' --archive-type tar.gz

# For versioning, use URL patterns
ii repo add tarball myapp 'http://myserver.com/myapp-${VERSION}.tar.gz' \
  --archive-type tar.gz \
  --latest-version-url 'http://myserver.com/latest-version.txt'
```

## See Also

- [Cross-Distro Installation](cross-install.md) - For DEB/RPM packages from other distributions
- [Git Releases Guide](git-releases.md) - For installing from GitHub/GitLab
- [Configuration Guide](configuration.md) - For advanced configuration options
- [Slots Guide](slots.md) - For version management

# Command Reference - ii v2.0

This document provides detailed information about all available commands in ii.

## Table of Contents

- [Installation Commands](#installation-commands)
- [Repository Commands](#repository-commands)
- [Cross-Distro Commands](#cross-distro-commands)
- [History Commands](#history-commands)
- [Build Commands](#build-commands)
- [Utility Commands](#utility-commands)

---

## Installation Commands

### `install`

Install one or more packages.

```bash
ii install <package> [package...]
```

**Description:**
Attempts to install packages using the native package manager. If the package is not found in native repositories, ii will search configured foreign repositories and, on Arch Linux, attempt to build and install the package.

**Examples:**
```bash
# Install a single package
ii install neovim

# Install multiple packages
ii install neovim git curl

# Install with verbose output
ii install --verbose neovim
```

**Behavior:**
1. Checks if package is already installed
2. Attempts native package manager installation
3. If not found, searches configured repositories
4. On Arch Linux: downloads, generates PKGBUILD, builds, and installs
5. Records operation in history

**Exit Codes:**
- `0` - Success
- `1` - Error (package not found, build failed, etc.)

---

### `remove`

Remove one or more installed packages.

```bash
ii remove <package> [package...]
```

**Description:**
Removes packages using the native package manager.

**Examples:**
```bash
# Remove a single package
ii remove neovim

# Remove multiple packages
ii remove neovim git curl
```

**Behavior:**
1. Checks if package is installed
2. Removes using native package manager
3. Records operation in history

---

### `update`

Update all installed packages.

```bash
ii update
```

**Description:**
Updates all packages to their latest versions using the native package manager.

**Examples:**
```bash
# Update all packages
ii update

# Update with verbose output
ii update --verbose
```

**Behavior:**
1. Refreshes package lists
2. Updates all installed packages
3. Records operation in history

---

### `refresh`

Refresh package cache/lists.

```bash
ii refresh
```

**Description:**
Refreshes the package cache/lists from configured repositories.

**Examples:**
```bash
# Refresh package lists
ii refresh
```

**Behavior:**
1. Updates native package manager cache
2. Refreshes foreign repository metadata
3. Records operation in history

---

### `ri`

Refresh and install packages in one command.

```bash
ii ri <package> [package...]
```

**Description:**
Combines `refresh` and `install` operations. Useful when you want to ensure you have the latest package information before installing.

**Examples:**
```bash
# Refresh and install a package
ii ri neovim

# Refresh and install multiple packages
ii ri neovim git curl
```

**Behavior:**
1. Refreshes package lists
2. Installs specified packages
3. Records both operations in history

---

## Repository Commands

### `repo add`

Add a new repository.

```bash
ii repo add <type> <name> <url> [options]
```

**Description:**
Adds a new repository to ii's configuration. Supports DEB, RPM, and tarball repositories.

**Repository Types:**

#### DEB Repository
```bash
ii repo add deb <name> <url> <dist> <component>
```

**Parameters:**
- `name` - Repository identifier
- `url` - Repository base URL
- `dist` - Distribution codename (e.g., `jammy`, `focal`)
- `component` - Repository component (e.g., `main`, `contrib`)

**Examples:**
```bash
# Add Ubuntu repository
ii repo add deb ubuntu-repo https://archive.ubuntu.com/ubuntu jammy main

# Add third-party DEB repository
ii repo add deb vscode https://packages.microsoft.com/repos/vscode stable main
```

#### RPM Repository
```bash
ii repo add rpm <name> <url>
```

**Parameters:**
- `name` - Repository identifier
- `url` - Repository base URL

**Examples:**
```bash
# Add RPM repository
ii repo add rpm fedora-repo https://download.fedoraproject.org/pub/fedora/linux/releases

# Add third-party RPM repository
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64
```

#### Tarball Repository
```bash
ii repo add tarball <name> <url> [archive_type] [install_path]
```

**Parameters:**
- `name` - Repository identifier
- `url` - Repository base URL
- `archive_type` - Archive type (default: `tar.gz`)
- `install_path` - Installation path (optional)

**⚠️ IMPORTANT: Quote URLs with special characters**
If your URL contains special shell characters like `&`, `?`, or spaces, you **must** wrap the URL in quotes:
```bash
# WRONG - This will run in background due to & character
ii repo add tarball vscode https://code.visualstudio.com/sha/download?build=stable&os=linux-x64

# CORRECT - URL is quoted
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64'
```

**Examples:**
```bash
# Add tarball repository
ii repo add tarball my-apps https://example.com/tarballs

# Add tarball repository with custom archive type
ii repo add tarball my-apps https://example.com/tarballs tar.bz2 /opt/apps

# Add tarball repository with URL containing special characters (QUOTED)
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64'
```

---

### `repo list`

List all configured repositories.

```bash
ii repo list
```

**Description:**
Displays all configured repositories with their status (enabled/disabled).

**Examples:**
```bash
# List all repositories
ii repo list
```

**Output:**
```
Configured Repositories:
  ubuntu-repo (DEB) - enabled
  vscode (DEB) - enabled
  fedora-repo (RPM) - disabled
  my-apps (Tarball) - enabled
```

---

### `repo remove`

Remove a repository.

```bash
ii repo remove <name>
```

**Description:**
Removes a repository from ii's configuration.

**Examples:**
```bash
# Remove a repository
ii repo remove ubuntu-repo
```

---

### `repo search`

Search for a package in configured repositories.

```bash
ii repo search <package>
```

**Description:**
Searches for a package across all configured repositories.

**Examples:**
```bash
# Search for a package
ii repo search neovim

# Search with verbose output
ii repo search --verbose neovim
```

**Output:**
```
Searching for 'neovim' in repositories...

Found in ubuntu-repo:
  neovim (0.9.0)
    Filename: neovim_0.9.0_amd64.deb
    URL: https://archive.ubuntu.com/ubuntu/pool/main/n/neovim/neovim_0.9.0_amd64.deb
```

---

## Cross-Distro Commands

### `cross list`

List all configured cross-distro packages and their install status.

```bash
ii cross list
```

**Description:**
Displays all cross-distro packages that have been configured or installed, showing their current version, latest available version, and update status.

**Examples:**
```bash
# List all cross-distro packages
ii cross list

# List with verbose output
ii cross list --verbose
```

**Output:**
```
Cross-Distro Packages:
  vscode (Tarball)
    Installed: 1.85.1
    Latest: 1.86.0
    Status: Update available
    Repo: vscode-repo

  google-chrome (RPM)
    Installed: 121.0.6167.85
    Latest: 121.0.6167.85
    Status: Up to date
    Repo: chrome-repo
```

---

### `cross refresh`

Refresh metadata from DEB/RPM repos and check tarball latest-links.

```bash
ii cross refresh
```

**Description:**
Refreshes metadata from all configured repositories with rate limiting and DDOS protection. For tarball repositories, it uses HEAD-only requests to check latest versions without downloading the full tarball.

**Rate Limiting:**
- Per-domain: 1 request per 2 seconds
- Global: Max 5 concurrent requests
- Exponential backoff on 429/503 responses
- Version caching: 1 hour TTL

**Examples:**
```bash
# Refresh all repositories
ii cross refresh

# Refresh with verbose output
ii cross refresh --verbose
```

**Behavior:**
1. Loads all configured repositories from config
2. Groups by type (DEB, RPM, Tarball)
3. Processes DEB repos: Downloads Packages.gz/Packages.xz
4. Processes RPM repos: Downloads repodata/primary.xml.gz
5. Processes Tarball repos:
   - Sends HEAD request to "latest" URL
   - Follows redirects (max 5 hops)
   - Extracts version from final URL or Location header
   - Stores version in cache with timestamp
   - Applies rate limiting between requests
6. Saves refreshed metadata to local cache

**Output:**
```
Refreshing cross-distro repositories...
  ✓ ubuntu-repo (DEB) - 2.3s
  ✓ vscode-repo (Tarball) - 1.1s
  ✓ chrome-repo (RPM) - 1.8s

Refresh complete: 3/3 repositories updated
```

---

### `cross update`

Update cross-distro packages.

```bash
ii cross update [package]
```

**Description:**
Updates one or all cross-distro packages to their latest versions. If no package is specified, updates all installed cross-distro packages.

**Examples:**
```bash
# Update a specific package
ii cross update vscode

# Update all cross-distro packages
ii cross update

# Update with verbose output
ii cross update --verbose vscode
```

**Behavior:**
1. Queries all configured repositories for latest versions
2. For tarballs: Uses cached version from `ii cross refresh` or performs HEAD request
3. Compares with installed versions
4. Reports available updates with version diff
5. Downloads, builds, and installs updated packages
6. Updates tracking database

**Output:**
```
Checking for updates...
  vscode: 1.85.1 → 1.86.0 (update available)
  google-chrome: 1.21.0.6167.85 (up to date)

Updating vscode...
  Downloading: https://update.code.visualstudio.com/1.86.0/linux-x64/stable
  Generating PKGBUILD...
  Building with makepkg...
  Installing package...

Update complete: 1 package updated
```

---

## History Commands

### `history`

Show operation history.

```bash
ii history [--limit <n>]
```

**Description:**
Displays the history of package operations performed by ii.

**Options:**
- `--limit <n>` - Limit the number of entries shown (default: 20)

**Examples:**
```bash
# Show last 20 operations
ii history

# Show last 10 operations
ii history --limit 10

# Show all operations
ii history --limit 0
```

**Output:**
```
Operation History:
  1. Install neovim - 2024-01-15 10:30:00 UTC
  2. Install git - 2024-01-15 10:31:00 UTC
  3. Remove vim - 2024-01-15 10:32:00 UTC
  4. InstallSys curl - 2024-01-15 10:33:00 UTC
```

---

### `undo`

Undo a previous operation.

```bash
ii undo <id>
```

**Description:**
Reverses a previous operation. Install operations become remove operations, and vice versa.

**Examples:**
```bash
# Undo operation with ID 5
ii undo 5

# Undo with verbose output
ii undo --verbose 5
```

**Behavior:**
1. Loads operation from history database
2. Determines inverse action:
   - Install → Remove
   - Remove → Install
   - InstallSys → Remove
3. Executes inverse action
4. Records new operation in history

---

## Build Commands

### `build`

Build a package from PKGBUILD.

```bash
ii build <path> [--install]
```

**Description:**
Builds a package from a PKGBUILD file. Optionally installs the built package.

**Options:**
- `--install` - Install the package after building

**Examples:**
```bash
# Build a package
ii build ./path/to/PKGBUILD

# Build and install
ii build ./path/to/PKGBUILD --install

# Build with verbose output
ii build --verbose ./path/to/PKGBUILD
```

**Behavior:**
1. Validates PKGBUILD file
2. Generates package using makepkg
3. Optionally installs the built package
4. Records operation in history

---

## Utility Commands

### `search`

Search for packages in configured repositories.

```bash
ii search <package>
```

**Description:**
Searches for a package across all configured repositories. Alias for `repo search`.

**Examples:**
```bash
# Search for a package
ii search neovim
```

---

### `version`

Display version information.

```bash
ii version
```

**Description:**
Displays the current version of ii.

**Examples:**
```bash
# Show version
ii version
```

**Output:**
```
ii v2.0.0
```

---

## Global Options

The following options can be used with any command:

### `--verbose` / `-v`

Enable verbose output.

```bash
ii --verbose install neovim
```

### `--quiet` / `-q`

Suppress non-error output.

```bash
ii --quiet install neovim
```

### `--help` / `-h`

Display help information.

```bash
ii --help
ii install --help
```

---

## Exit Codes

All ii commands return the following exit codes:

- `0` - Success
- `1` - General error
- `2` - Invalid usage
- `3` - Package not found
- `4` - Build failed
- `5` - Download failed
- `6` - Verification failed

---

## Environment Variables

### `RUST_LOG`

Set the logging level for debugging.

```bash
RUST_LOG=debug ii install neovim
RUST_LOG=trace ii install neovim
```

**Available levels:**
- `error` - Only errors
- `warn` - Warnings and errors
- `info` - Info, warnings, and errors (default)
- `debug` - Debug info and above
- `trace` - All log messages

### `II_CONFIG_DIR`

Set a custom configuration directory.

```bash
II_CONFIG_DIR=/custom/path ii install neovim
```

Default: `~/.config/ii/`

---

## Tips and Best Practices

1. **Always refresh before installing**: Use `ii ri` instead of `ii install` to ensure you have the latest package information.

2. **Check history before undoing**: Use `ii history` to find the operation ID before running `ii undo`.

3. **Use verbose mode for debugging**: Add `--verbose` to any command to see detailed output.

4. **Enable debug logging**: Set `RUST_LOG=debug` for troubleshooting issues.

5. **Check logs**: View `~/.config/ii/ii.log` for detailed operation logs.

6. **Test repositories**: After adding a repository, use `ii repo search` to verify it's working.

7. **Build in clean environment**: When building packages, ensure you have `base-devel` installed on Arch Linux.

8. **Refresh cross-distro packages regularly**: Use `ii cross refresh` to check for updates without downloading full tarballs. The rate limiting ensures you won't overwhelm package providers.

9. **Check for updates before installing**: Use `ii cross list` to see which cross-distro packages have updates available before running `ii cross update`.

10. **Version caching benefits**: The `ii cross refresh` command caches version information for 1 hour, so subsequent checks are faster and don't hit the remote servers.

---

## See Also

- [API Documentation](api.md)
- [Architecture Documentation](architecture.md)
- [README](../README.md)

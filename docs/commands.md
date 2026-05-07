# Command Reference

Complete command documentation for ii.

## Global Options

| Option | Description |
| --- | --- |
| `-a`, `--animation <ANIMATION>` | Loading animation type (dots, moon, bar, rainbow, bouncing, typing, pacman, snake, moving_dots, random) |
| `--demo` | Run loading animation demo |
| `-p`, `--process <TYPE>` | Choose process type for demo: fetch, install, compute (default: fetch) |
| `-n`, `--name <NAME>` | Set a custom name for demo greeting |
| `-v`, `--verbose` | Verbose output |
| `--debug` | Enable global debug diagnostics logging |
| `--debug-log <PATH>` | Custom debug diagnostics log path (implies --debug) |
| `--dry-run` | Dry run mode (show commands without executing) |
| `--system` | Force system-wide mode (requires root/sudo). Native packages always require system-wide mode. |
| `--user` | Force user-local mode (no sudo required). Not valid for native packages or DEB/RPM/ZST cross-distro. Supported for: Flatpak, AppImage, Tarball, Build, Git, URL. |
| `-y`, `--yes` | Auto-answer yes to all prompts |
| `--no-confirm` | Skip all prompts (for scripts) |
| `--cache-dir <PATH>` | Override cache directory for this run |
| `--no-auto-cleanup` | Disable startup auto-cleanup for this run |
| `--cache-threshold <SIZE>` | Override startup cleanup threshold (e.g., 500MB, 2GB) |
| `--theme <THEME>` | Override theme (default, dark, light, monochrome) |
| `--concurrent <N>` | Max concurrent downloads (1-16, default: 4) |
| `--no-parallel` | Disable parallel downloads (same as --concurrent 1) |
| `--slot <SLOT>` | Install to a specific slot (for multiple versions). Example: `ii firefox --slot nightly` |
| `-h`, `--help` | Display help information |
| `-V`, `--version` | Display version information |

---

## Installation Commands

### install

Install one or more packages. The `install` keyword is optional.

```bash
ii install <package> [package...] [options]
ii <package> [package...] [options]
```

**Install Options:**

| Option | Description |
| --- | --- |
| `--format <FORMAT>` | Preferred release asset format for git installs. Supported: tar.gz, tar.xz, tar.bz2, tar.zst, zip, rpm, deb, appimage |
| `--asset <NUMBER\|NAME>` | Release asset selection for git installs (1-based index or exact file name) |
| `--prerelease` | Include pre-release versions when selecting the latest git release |
| `--version <VERSION>` | Install a specific git release tag/version (for `git:` URLs) |
| `--arch <ARCH>` | Override architecture detection for git asset matching (x86_64, aarch64, armv7l, armhf, i686) |
| `--libc <LIBC>` | Override libc detection for git asset matching (gnu or musl) |
| `--component <NAME>` | Install specific binary from multi-binary packages |
| `--link-all` | Link all binaries from the package (useful for language toolchains) |
| `--desktop` | Create a .desktop file (show in app launcher) |
| `--cli` | Skip .desktop file creation (CLI-only install) |
| `--name <NAME>` | Override package name for `url:` installs (used for binary name, cache, and launcher) |

**Examples:**

```bash
# Native packages
ii htop
ii htop git curl

# Local/remote files
ii ./package.deb
ii https://example.com/downloads/package.deb

# Repository-specific installs
ii deb:vscode
ii tar:vscode
ii rpm:vscode
ii zst:package-name

# Git releases
ii git:https://github.com/sharkdp/bat --format tar.gz
ii git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii git:https://github.com/nathansandev/tulipscript --component garden
ii git:https://github.com/nathansandev/tulipscript --link-all

# URL installs (direct download)
ii url:https://example.com/app-1.0.0-x86_64-linux.tar.gz
ii url:https://example.com/tool-v2.AppImage --name mytool
ii url:https://example.com/package.deb

# Desktop entry control
ii tar:vscode --desktop
ii git:https://github.com/sharkdp/bat --cli

# With slot
ii firefox --slot nightly
```

### remove

Remove installed packages.

```bash
ii remove <package> [package...] [options]
```

**Remove Options:**

| Option | Description |
| --- | --- |
| `--all-slots` | Remove all slots for the package(s) |

**Examples:**

```bash
ii remove htop
ii remove firefox --all-slots
ii remove lazygit@v0.60
```

### purge

Purge one or more packages (remove including configuration files).

```bash
ii purge <package> [package...]
```

**Note:** This command removes the package and its configuration files. Use with caution.

### update

Update installed packages.

```bash
ii update [package...]
```

**Examples:**

```bash
# Refresh metadata and update all supported package types
ii

# Update all package types without an explicit refresh first
ii update

# Update a specific installed package
ii update ii

# Update by package source type (all installed packages of that type)
ii update git:
ii update :tar
ii update deb:
ii update rpm:
ii update zst:
ii update appi:
ii update appimage:
ii update app:
ii update flatpak:
ii update fp:
ii update fpk:
ii update sys:
ii update pm:
ii update native:

# Shortcut update forms (equivalent to ii update <type>:)
ii git:
ii :tar
ii deb:
ii rpm:
ii zst:
ii appi:
ii appimage:
ii app:
ii flatpak:
ii fp:
ii fpk:
ii sys:
ii pm:
ii native:
```

### refresh

Refresh package manager cache. Supports optional type filter to refresh only specific repository types.

```bash
ii refresh [type_filter]
```

**Examples:**

```bash
# Refresh all
ii refresh

# Refresh only DEB repositories
ii refresh deb:

# Refresh only tarball repositories
ii refresh tar:

# Refresh only native package manager cache
ii refresh native:
```

### ri

Refresh and install packages in one command.

```bash
ii ri <package> [package...]
```

Equivalent to running `ii refresh` followed by an install.

### ru

Refresh and update in one command.

```bash
ii ru [type_filter]
```

Refreshes repositories then updates packages. With a type filter, refreshes only that type's repos and updates only that type.

**Examples:**

```bash
# Refresh all repos, then update all packages
ii ru

# Refresh DEB repos, then update DEB packages
ii ru deb:

# Refresh tar repos, then update tar packages
ii ru tar:

# Update git packages (no repo refresh needed)
ii ru git:
```

---

## Repository Commands

### repo add

Add a new repository to the configuration.

```bash
ii repo add <type> <name> <url> [options]
```

**Add Options:**

| Option | Description |
| --- | --- |
| `-d`, `--dist <DIST>` | Distribution (for DEB repos) |
| `-c`, `--component <COMPONENT>` | Component (for DEB repos) |
| `--key-url <URL>` | GPG key URL (for DEB/RPM repos) |
| `--no-key` | Skip GPG key verification (DANGEROUS) |
| `-a`, `--archive-type <TYPE>` | Archive type (for tarball repos) |
| `-i`, `--install-path <PATH>` | Install path (for tarball repos) |

**DEB Repository:**

```bash
# Using positional arguments
ii repo add deb vscode https://packages.microsoft.com/repos/vscode stable main

# Using flags
ii repo add deb vscode https://packages.microsoft.com/repos/vscode --dist stable --component main

# With GPG key
ii repo add deb my-repo https://deb.example.com --dist jammy --component main --key-url https://example.com/key.asc
```

**RPM Repository:**

```bash
ii repo add rpm fedora https://download.fedoraproject.org/pub/fedora/linux/releases

# With GPG key
ii repo add rpm fedora https://download.fedoraproject.org/pub/fedora/linux/releases --key-url https://example.com/key.asc
```

**Tarball Repository:**

```bash
ii repo add tarball my-apps https://example.com/tarballs --archive-type tar.gz --install-path /opt/my-apps

# Note: Quote URLs containing special characters (&, ?, spaces)
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64'
```

### repo list

List all configured repositories.

```bash
ii repo list
```

### repo remove

Remove a configured repository.

```bash
ii repo remove <name>
```

### repo search

Search for packages in configured repositories.

```bash
ii repo search <package>
```

### repo sync

Synchronize repositories between config and database. Adds new repos, updates changed repos, and removes orphaned repos.

```bash
ii repo sync
```

### repo status

Show drift status between config and database without making changes.

```bash
ii repo status
```

---

## Source-Type Shortcuts

Package source types are selected with `type:` prefixes. A prefix with a package name installs that package. A prefix without a package name updates installed packages of that type.

| Prefix | Install example | Update example |
| --- | --- | --- |
| Native system packages | `ii htop` | `ii sys:` or `ii pm:` |
| Git releases | `ii git:https://github.com/sharkdp/bat` | `ii git:` |
| URL (direct download) | `ii url:https://example.com/app.tar.gz` | — |
| Tarball repositories | `ii tar:vscode` | `ii tar:` or `ii tarball:` |
| DEB repositories | `ii deb:firefox` | `ii deb:` |
| RPM repositories | `ii rpm:google-chrome-stable` | `ii rpm:` |
| Arch `.pkg.tar.zst` repositories | `ii zst:package-name` | `ii zst:` |
| AppImage | `ii appi:https://example.com/App-x86_64.AppImage` | `ii appi:`, `ii appimage:`, or `ii app:` |
| Flatpak | `ii flatpak:com.spotify.Client` | `ii flatpak:`, `ii fp:`, or `ii fpk:` |

**All supported source selectors:**

| Source type | Supported selectors |
| --- | --- |
| Native system packages | `sys`, `system`, `pm`, `native`, `apt`, `dnf`, `pac`, `pacman`, `zypper`, `apk` |
| Git releases | `git` |
| URL (direct download) | `url` |
| Tarball repositories | `tar`, `tarball` |
| DEB repositories | `deb` |
| RPM repositories | `rpm` |
| ZST repositories | `zst` |
| AppImage | `appi`, `appimage`, `app` |
| Flatpak | `flatpak`, `fp`, `fpk` |

**Examples:**

```bash
# Install from a typed source
ii deb:firefox
ii rpm:google-chrome-stable
ii tar:vscode
ii url:https://example.com/tool-1.0.tar.gz

# Update by source type
ii git:
ii deb:
ii flatpak:

# Refresh repository metadata and update all supported package types
ii
```

### remove typed packages

Remove one or more installed typed packages with the regular remove command.

```bash
ii remove <package> [package...]
```

---

## Tarball Tool Management Commands

### tar install

Install a tar-managed tool (go, nodejs, rust, python, etc.).

```bash
ii tar install <package> [options]
```

**Install Options:**

| Option | Description |
| --- | --- |
| `--version <VERSION>` | Tool version (required) |
| `--slot <SLOT>` | Slot name (defaults to major.minor) |
| `--url <URL>` | Override download URL |
| `--checksum <SHA256>` | Explicit SHA256 checksum |
| `--checksum-url <URL>` | URL to checksum file/content |
| `--no-default` | Do not set this slot as default |

**Examples:**

```bash
ii tar install go --version 1.21.5
ii tar install nodejs --version 20.10.0 --slot lts
ii tar install rust --version 1.75.0 --slot stable --no-default
```

### tar list

List installed tar-managed tools.

```bash
ii tar list [package]
```

### tar run

Run a tar-managed tool from default slot or package@slot.

```bash
ii tar run <package> [args...]
```

**Examples:**

```bash
ii tar run go --version
ii tar run node@20 --version
```

### tar default

Set default slot for a package.

```bash
ii tar default <package> <slot>
```

**Example:**

```bash
ii tar default go 1.21
```

### tar cleanup

Cleanup orphaned tar slot artifacts or a specific slot.

```bash
ii tar cleanup [package] [options]
```

**Cleanup Options:**

| Option | Description |
| --- | --- |
| `--slot <SLOT>` | Slot name (requires package) |

---

## App Configuration Commands

### app-config list

List all packages with customizations.

```bash
ii app-config list
```

### app-config show

Show configuration for a specific package.

```bash
ii app-config show <package>
```

### app-config set

Set configuration for a package.

```bash
ii app-config set <package> [options]
```

**Set Options:**

| Option | Description |
| --- | --- |
| `--custom-name <NAME>` | Custom display name |
| `--custom-desktop <PATH>` | Custom desktop file path |
| `--post-hook <PATH>` | Post-installation hook script path |

**Examples:**

```bash
# Set custom name
ii app-config set vscode --custom-name "Visual Studio Code"

# Set post hook
ii app-config set vscode --post-hook /path/to/post-install.sh

# Set multiple options
ii app-config set vscode --custom-name "VS Code" --post-hook /path/to/hook.sh
```

**Workflow Example:**

```bash
# 1. Add a tarball repository
ii repo add tarball vscode https://code.visualstudio.com/sha/download?build=stable&os=linux-x64

# 2. Set up app configuration with hooks BEFORE installing
ii app-config set vscode --custom-name "Visual Studio Code" --post-hook ~/.config/ii/hooks/vscode-post.sh

# 3. Install the package (hooks will run automatically)
ii tar:vscode
```

### app-config edit

Edit configuration for a package using the default editor.

```bash
ii app-config edit <package>
```

### app-config delete

Delete configuration for a package.

```bash
ii app-config delete <package>
```

**Note:** App configuration supports tarball, DEB, RPM, and URL package customization flows. Hooks are executed on both initial installation and subsequent updates.

---

## History Commands

### history

Show operation history.

```bash
ii history [options]
```

**History Options:**

| Option | Description |
| --- | --- |
| `-l`, `--limit <N>` | Limit number of entries |
| `--package <PACKAGE>` | Filter history by package name |
| `--operation <TYPE>` | Filter history by operation type (install, remove, update, purge, ...) |
| `--source <TYPE>` | Filter history by source type (native, git-github, appimage, url, ...) |

**Examples:**

```bash
# Show last 20 entries
ii history

# Show last 50 entries
ii history --limit 50

# Filter by package
ii history --package bat

# Filter by operation type
ii history --operation install

# Filter by source type
ii history --source git-github

# Combine filters
ii history --package vscode --operation update --limit 10
```

### undo

Reverse a previous operation.

```bash
ii undo [id]
```

**Examples:**

```bash
# Undo last operation
ii undo

# Undo specific operation by ID
ii undo 5
```

### redo

Redo the last undone operation, or a specific operation by ID.

```bash
ii redo [id]
```

**Examples:**

```bash
# Redo last undone operation
ii redo

# Redo specific operation by ID
ii redo 5
```

---

## Build Commands

### build

Build a package from a PKGBUILD file.

```bash
ii build <path> [options]
```

**Build Options:**

| Option | Description |
| --- | --- |
| `-i`, `--install` | Install after building |

**Examples:**

```bash
# Build only
ii build /path/to/PKGBUILD

# Build and install
ii build /path/to/PKGBUILD --install
```

---

## Utility Commands

### search

Search for packages across all repositories.

```bash
ii search <package>
```

### list

List installed packages with optional filtering.

```bash
ii list [type_filter] [options]
```

**List Options:**

| Option | Description |
| --- | --- |
| `<type_filter>` | Optional source type filter: `git:`, `tar:`, `deb:`, `rpm:`, `appi:`, `appimage:`, `app:`, `flatpak:`, `fpk:`, `native:`, `sys:` |
| `--name <NAME>` | Filter by package name (case-insensitive substring match) |
| `--updates` | Show only packages with updates available |
| `--slots` | Show packages with slot information (display multiple versions) |

**Examples:**

```bash
# List all packages
ii list

# List only git-installed packages
ii list git:

# List only tarball packages
ii list tar:

# List only native packages
ii list native:

# List packages with updates available
ii list --updates

# List packages with slot information
ii list --slots

# Combine filters
ii list git: --name firefox --updates
```

**Type Filters:**

- `git:` — Git-installed packages (GitHub, GitLab)
- `tar:` — Tarball packages
- `deb:` — DEB packages
- `rpm:` — RPM packages
- `appi:`, `appimage:`, `app:` — AppImage packages
- `flatpak:`, `fpk:` — Flatpak packages
- `native:` / `sys:` — Native system packages

### run

Run an installed package.

```bash
ii run <package> [options]
```

**Run Options:**

| Option | Description |
| --- | --- |
| `--slot <SLOT>` | Slot to run (alternative to @syntax) |
| `-b`, `--background` | Run in background without waiting for the process to exit |

**Examples:**

```bash
# Run default slot
ii run firefox

# Run specific slot using @syntax
ii run firefox@nightly

# Run specific slot using flag
ii run firefox --slot nightly

# Run in background
ii run firefox --background
```

### cleanup

Clean cache entries.

```bash
ii cleanup [options]
```

**Cleanup Options:**

| Option | Description |
| --- | --- |
| `--all` | Clean all cache entries |
| `--expired` | Clean only expired entries |
| `--downloads` | Clean download cache only |
| `--git` | Clean git metadata cache only |
| `--repo` | Clean repository metadata cache only |

**Examples:**

```bash
# Clean all cache
ii cleanup --all

# Clean only expired entries
ii cleanup --expired

# Clean specific cache types
ii cleanup --downloads
ii cleanup --git
ii cleanup --repo

# Combine options
ii cleanup --expired --downloads --git
```

### version

Display version information.

```bash
ii version
```

---

## Environment Variables

| Variable | Description | Default |
| --- | --- | --- |
| `RUST_LOG` | Logging level (error, warn, info, debug, trace) | `info` |
| `II_CONFIG_DIR` | Custom configuration directory | `~/.config/ii/` |
| `II_THEME` | Override theme (default, dark, light, monochrome) | `default` |
| `II_CACHE_DIR` | Override cache directory | `~/.cache/ii/` |
| `II_CACHE_DOWNLOAD_TTL` | Cache download TTL duration | `7d` |
| `II_CACHE_GIT_METADATA_TTL` | Git metadata cache TTL duration | `1h` |
| `II_CACHE_REPO_METADATA_TTL` | Repository metadata cache TTL duration | `6h` |
| `II_CACHE_AUTO_CLEANUP` | Enable/disable auto cleanup | `true` |
| `II_CACHE_AUTO_CLEANUP_THRESHOLD` | Auto cleanup threshold size | `500MB` |
| `II_CACHE_MAX_CACHE_SIZE` | Maximum cache size | `2GB` |
| `NO_COLOR` | Disable colored output | (unset) |
| `TERM` | Terminal type for color detection | (auto) |
| `COLORTERM` | Enable true color support | (auto) |

**Examples:**

```bash
# Enable debug logging
RUST_LOG=debug ii vim

# Use custom config directory
II_CONFIG_DIR=/custom/path ii vim

# Set theme
II_THEME=dark ii vim

# Set cache directory
II_CACHE_DIR=/tmp/ii-cache ii vim
```

---

## Exit Codes

| Code | Description |
| --- | --- |
| 0 | Success |
| 1 | General error |
| 2 | Invalid usage |
| 3 | Package not found |
| 4 | Build failed |
| 5 | Download failed |
| 6 | Verification failed |

---

<div align="center">

**[↑ README](../README.md)** · **[Configuration →](configuration.md)**

</div>

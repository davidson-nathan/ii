# Tarball Packages

Install pre-built binaries from tarball archives on any Linux distribution.

## Overview

Tarball packages contain pre-compiled binaries in archive format. They work on every distro.

| Format | Extension |
| --- | --- |
| Gzip | `.tar.gz` / `.tgz` |
| XZ | `.tar.xz` |
| Bzip2 | `.tar.bz2` / `.tbz2` |
| Zstd | `.tar.zst` / `.tzst` |

```bash
ii tar:package-name
```

## Adding Repositories

```bash
ii repo add tarball <name> <url> --archive-type <type>
```

| Option | Required | Description |
| --- | --- | --- |
| `<name>` | Yes | Repository identifier |
| `<url>` | HTTPS URL | URL to the tarball |
| `--archive-type` | Yes | `tar.gz`, `tar.xz`, `tar.bz2` |

**Example — VS Code:**

```bash
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64' --archive-type tar.gz
ii refresh
ii tar:vscode
```

## Direct Installation

Install without adding a repository:

```bash
# From URL
ii url:https://example.com/app-1.0.0.tar.gz

# Local file
ii ./app-1.0.0.tar.gz
```

See [URL Installation](url-install.md) for full details on direct URL installs.

## Installation Paths

| Context | App Directory | Launcher |
| --- | --- | --- |
| User (non-root) | `~/.local/share/ii/apps/<package>` | `~/.local/bin/<package>` |
| Root/System | `/opt/ii/apps/<package>` | `/usr/local/bin/<package>` |

> Ensure `~/.local/bin` is in your `PATH` for user installations.

## Desktop Integration

```bash
ii tar:vscode --desktop     # Always create desktop entry
ii tar:vscode --cli         # Never create desktop entry
ii tar:vscode               # Ask interactively (default)
```

Desktop entries go to:
- **User:** `~/.local/share/applications/`
- **System:** `/usr/local/share/applications/`

## App Customization

Per-package customization via `apps.d/` config files:

```bash
# Set custom name and post-install hook
ii app-config set vscode --custom-name "Visual Studio Code" --post-hook ~/.config/ii/hooks/vscode-post.sh

# Install (hooks run automatically)
ii tar:vscode
```

See [Configuration → App Configuration](../configuration.md#app-configuration) for full format details.

## Language Toolchain Management

The `ii tar` subcommand manages language runtimes and development tools with slot-aware versioning.

### Install a Tool

```bash
ii tar install go --version 1.22.5
ii tar install nodejs --version 20.10.0 --slot lts
ii tar install rust --version 1.75.0 --slot stable --no-default
```

| Option | Description |
| --- | --- |
| `--version <VERSION>` | Tool version (required) |
| `--slot <SLOT>` | Slot name (defaults to major.minor) |
| `--url <URL>` | Override download URL |
| `--checksum <SHA256>` | Explicit SHA256 checksum |
| `--checksum-url <URL>` | URL to checksum file |
| `--no-default` | Don't set this slot as default |

### List Installed Tools

```bash
ii tar list          # All tools
ii tar list go       # Specific tool
```

### Run a Tool

```bash
ii tar run go version        # Default slot
ii tar run go@1.21 version   # Specific slot
```

### Switch Default Version

```bash
ii tar default go 1.22
```

### Cleanup

```bash
ii tar cleanup               # Remove orphaned artifacts
ii tar cleanup go --slot 1.21 # Remove specific slot
```

### Supported Tools

ii has built-in registries for:
- **Go** — downloads from `go.dev/dl/`
- **Node.js** — downloads from `nodejs.org/dist/`
- **Rust** — downloads from `static.rust-lang.org/dist/`
- **Python** — downloads from `python.org/ftp/python/`

### Go Workflow Example

```bash
# Install multiple Go versions
ii tar install go --version 1.21.0 --slot 1.21
ii tar install go --version 1.22.5 --slot 1.22
ii tar install go --version 1.23.0 --slot 1.23

# Set default
ii tar default go 1.22

# Verify
ii tar list go

# Build with specific version
ii tar run go@1.21 build -o app main.go
ii tar run go@1.23 test ./...
```

## Updating

```bash
ii tar:vscode        # Reinstall (fetches latest from repo)
ii tar:vscode --slot insiders  # Update specific slot
```

## Removing

```bash
ii remove vscode
ii remove vscode@insiders     # Specific slot
ii remove vscode --all-slots  # All versions
```

## Troubleshooting

**Binary not found:**

```bash
# Check launcher target
cat ~/.local/bin/vscode
# Verify binary exists
ls -la ~/.local/share/ii/apps/vscode/
```

**Desktop entry not showing:**

```bash
ls ~/.local/share/applications/vscode.desktop
update-desktop-database ~/.local/share/applications/
```

---

<div align="center">

**[← Cross-Distro](cross-install.md)** · **[Git Releases →](git-releases.md)**

</div>

# URL Installation

Install any package from a direct download URL — no repository needed.

## Overview

`url:` installs download an archive from a direct URL, detect its format, extract it, and wire up launchers. Designed for specific versions, legacy releases, or packages not available through repositories.

```bash
ii url:https://example.com/app-1.0.0-x86_64-linux.tar.gz
```

## Supported Formats

ii auto-detects the format from the URL extension or file magic bytes after download:

| Format | Extension(s) |
| --- | --- |
| Gzip tarball | `.tar.gz`, `.tgz` |
| XZ tarball | `.tar.xz` |
| Bzip2 tarball | `.tar.bz2`, `.tbz2` |
| Zstd tarball | `.tar.zst`, `.tzst` |
| AppImage | `.AppImage` |
| DEB package | `.deb` |
| RPM package | `.rpm` |

If the URL has no extension (e.g., `?build=stable&os=linux-x64`), ii detects the format from the downloaded file's magic bytes.

## Usage

### Basic Install

```bash
ii url:https://example.com/app-1.0.0-x86_64-linux.tar.gz
```

ii automatically:
1. Downloads the file
2. Detects the package format
3. Extracts and finds the main executable
4. Creates a launcher symlink
5. Optionally creates a desktop entry
6. Records the installation in history

### Override Package Name

By default, ii extracts the package name from the URL path. Override it with `--name`:

```bash
ii url:https://example.com/downloads/v2/tool-x86_64.AppImage --name mytool
```

This creates `~/.local/bin/mytool` instead of deriving the name from the URL.

### Desktop Entry Control

```bash
ii url:https://example.com/app.tar.gz --desktop   # Create app launcher entry
ii url:https://example.com/app.tar.gz --cli        # Skip app launcher entry
```

### Slots

Install multiple versions side-by-side:

```bash
ii url:https://example.com/app-1.0.tar.gz --slot v1
ii url:https://example.com/app-2.0.tar.gz --slot v2

ii run app@v1
ii run app@v2
```

## How Name Detection Works

ii extracts the package name from the URL by:
1. Taking the last path segment
2. Skipping generic segments (`stable`, `latest`, `download`, `releases`, etc.)
3. Stripping known extensions (`.tar.gz`, `.AppImage`, etc.)
4. Falling back to the domain name if nothing matches

Examples:

| URL | Detected Name |
| --- | --- |
| `https://example.com/app-1.0.tar.gz` | `app-1.0` |
| `https://example.com/downloads/tool-v2.AppImage` | `tool-v2` |
| `https://go.dev/dl/go1.22.5.linux-amd64.tar.gz` | `go1.22.5.linux-amd64` |

Use `--name` when the URL produces an undesired name.

## Installation Paths

| Context | App Directory | Launcher |
| --- | --- | --- |
| User (non-root) | `~/.local/share/ii/apps/<package>` | `~/.local/bin/<package>` |
| Root/System | `/opt/ii/apps/<package>` | `/usr/local/bin/<package>` |

## Caching

Downloads are cached in `<cache_dir>/downloads/`. If the same URL is requested again, ii reuses the cached file. Cache is keyed by URL hash, so URLs with dynamic parameters always download fresh.

## Updating

URL-installed packages don't have automatic update sources. To update, reinstall with the same or new URL:

```bash
ii url:https://example.com/app-2.0.tar.gz
```

## Removing

```bash
ii remove <package>
ii remove <package>@<slot>
ii remove <package> --all-slots
```

## Security

- All downloads require **HTTPS** by default (plain HTTP is rejected)
- Path traversal attacks are prevented during extraction (archive paths are sanitized)
- When running as root, downloads are performed by an unprivileged worker process
- Existing installations are backed up before replacement and restored on failure

### Exception: trusted HTTP mirrors

For air-gapped or local HTTP-only mirrors, set `II_ALLOW_HTTP=1` (or `true`/`yes`).
Use only on trusted networks; this disables the default HTTPS-only policy for that process.

```bash
II_ALLOW_HTTP=1 ii url:http://mirror.local/package.tar.gz
```

## URL Format

URLs must use **HTTPS** (unless `II_ALLOW_HTTP` is set):

```bash
# HTTPS (required by default)
ii url:https://example.com/package.tar.gz
```

---

<div align="center">

**[← Cross-Distro](cross-install.md)** · **[Git Releases →](git-releases.md)**

</div>

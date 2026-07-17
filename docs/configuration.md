# Configuration Guide

ii uses TOML configuration files stored in standard Linux directories.

## Directory Structure

### User Mode (Default)

```
~/.config/ii/
├── ii.conf              # Main configuration
├── repos.d/             # Repository configurations (.conf)
├── apps.d/              # App customizations (.conf)
├── user.d/              # User package configurations
├── keyrings/            # GPG keys
└── build/               # Build directory

~/.local/share/ii/
├── ii.db                # History database
└── journal/             # Operation journal

~/.cache/ii/
└── (downloaded packages, metadata)
```

### System Mode (requires sudo)

```
/etc/ii/
├── ii.conf
├── repos.d/
├── apps.d/
├── system.d/
├── keyrings/
└── build/

/var/lib/ii/
├── ii.db
└── journal/

/var/cache/ii/
└── (downloaded packages, metadata)
```

### Directory Summary

| Directory | User Mode | System Mode |
| --- | --- | --- |
| Config root | `~/.config/ii/` | `/etc/ii/` |
| Repositories | `~/.config/ii/repos.d/` | `/etc/ii/repos.d/` |
| App configs | `~/.config/ii/apps.d/` | `/etc/ii/apps.d/` |
| Keyrings | `~/.config/ii/keyrings/` | `/etc/ii/keyrings/` |
| Database | `~/.local/share/ii/ii.db` | `/var/lib/ii/ii.db` |
| Cache | `~/.cache/ii/` | `/var/cache/ii/` |
| Journal | `~/.local/share/ii/journal/` | `/var/lib/ii/journal/` |

All config files use `.conf` extension in TOML format.

## Main Config (`ii.conf`)

ii accepts `ii.conf` or `config.toml` as filenames.

```toml
# Top-level settings
loading_animation = "moving_dots"  # dots, moon, bar, rainbow, bouncing, typing, pacman, snake, moving_dots, random
dry_run = false
worker_user = "nobody"             # User for privilege-dropped workers (when running as root)

# Theme (alternative to [theme] table)
# theme = "default"

[theme]
name = "default"                   # default | dark | light | monochrome

[spinner]
theme = "ocean"                    # ocean | ember | mono
min_message_interval_ms = 500      # 50-10000ms

[git]
format_preference = "tar.gz"       # Preferred format for git release assets

[cache]
directory = ""                     # Empty = XDG default
download_ttl = "7d"                # e.g., 7d, 24h, 30m, 3600s
git_metadata_ttl = "1h"
repo_metadata_ttl = "6h"
auto_cleanup = true
auto_cleanup_threshold = "500MB"
max_cache_size = "2GB"

# Optional package/path blocklist. Empty or omitted = no restrictions.
[policy]
banned_packages = []               # Exact names (case-insensitive) or globs: "steam", "*-nightly"
banned_paths = []                  # Install path prefixes: "/opt/forbidden"
```

### Package policy (`[policy]`)

Operators can ban packages and install path prefixes. Checks run as **pre-flight** on install and update, **before** any system mutation. A banned package (including names with type prefixes like `deb:steam` or slots like `app@1.0`) hard-fails with a clear error. An empty policy has no user-visible overhead.

```toml
[policy]
banned_packages = ["steam", "telegram-desktop", "*-nightly"]
banned_paths = ["/opt/restricted", "/tmp/ii-banned"]
```

| Field | Meaning |
| --- | --- |
| `banned_packages` | Package names that must not be installed or updated. Supports simple `*` globs. |
| `banned_paths` | Path prefixes; any install target under a banned prefix is rejected. |


## Repository Configuration

Repositories are stored as individual `.conf` files in `repos.d/`. Only HTTPS URLs are accepted.

### DEB Repository

```toml
# repos.d/my-repo.conf
name = "my-repo"
url = "https://deb.example.com"
enabled = true

[deb]
type = "deb"
dist = "jammy"
component = "main"
key_url = "https://example.com/keys/deb.asc"  # optional
```

### RPM Repository

```toml
# repos.d/fedora-repo.conf
name = "fedora-repo"
url = "https://download.fedoraproject.org/pub/fedora/linux/releases"
enabled = true

[rpm]
type = "rpm"
key_url = "https://example.com/keys/rpm.asc"  # optional
```

### Tarball Repository

```toml
# repos.d/my-apps.conf
name = "my-apps"
url = "https://example.com/tarballs"
enabled = true

[tarball]
type = "tarball"
archive_type = "tar.gz"        # default: tar.gz
install_path = "/opt/my-apps"  # default: /usr/local
```

### ZST Repository

```toml
# repos.d/arch-repo.conf
name = "arch-repo"
url = "https://example.com/arch/packages"
enabled = true

[zst]
type = "zst"
arch = "x86_64"  # default: x86_64
```

## App Configuration

Per-package customizations stored in `apps.d/`:

```toml
# apps.d/vscode.conf
package_name = "vscode"
custom_name = "Visual Studio Code"
custom_desktop = "/path/to/custom.desktop"

[post_hook]
type = "post"
script_path = "/path/to/post-install.sh"
enabled = true
```

### Service-dependent packages

After install, ii inspects **files the package already shipped** (no ii-specific app config):

**Native / cross-format (DEB, RPM, ZST)**

1. List package files via the host package manager (`dpkg -L` / `rpm -ql` / `pacman -Ql`)
2. Keep system unit paths under `*/systemd/system/*.service`
3. Read each unit: keep long-running daemons that declare an `[Install]` section;
   skip oneshots, templates (`@`), and units without `[Install]`

**Extract-based installs (tar, git, url, AppImage)**

Same unit rules; discovery walks the **extract/install tree** for shipped
`.service` files (for example under `usr/lib/systemd/system/` in the archive).

**Interactive enable (desktop-entry style)**

If a suitable unit is found and is not already active, ii **asks**:

```text
:: Enable and start 'mullvad-daemon.service' for 'mullvad-vpn'? (requires sudo) [Y/n]
```

- **Yes** (default): runs `systemctl enable --now` (with `sudo` when not root).
  Units that only exist under an extract tree are copied to `/etc/systemd/system/`
  first so systemd can find them.
- **No**: install finishes without enabling the service.
- `-y` / `--no-confirm`: auto-accepts the enable prompt (same as other prompts).

Enable failures are warnings; they do not roll back the package install.

### Hook Environment Variables

| Variable | Description |
| --- | --- |
| `II_INSTALL_DIR` | Installation directory path |
| `II_HOOK_TYPE` | Hook type (`pre` or `post`) |

Hooks run on both initial installation and subsequent updates.

## Priority Order

Configuration values are resolved in this order (highest wins):

1. **CLI flags**: `ii --theme dark --cache-dir /path`
2. **Environment variables**: `II_THEME=dark`
3. **Config file**: `ii.conf`
4. **Built-in defaults**

## Environment Variables

### Cache Control

| Variable | Default |
| --- | --- |
| `II_CACHE_DIR` | `~/.cache/ii/` |
| `II_CACHE_DOWNLOAD_TTL` | `7d` |
| `II_CACHE_GIT_METADATA_TTL` | `1h` |
| `II_CACHE_REPO_METADATA_TTL` | `6h` |
| `II_CACHE_AUTO_CLEANUP` | `true` |
| `II_CACHE_AUTO_CLEANUP_THRESHOLD` | `500MB` |
| `II_CACHE_MAX_CACHE_SIZE` | `2GB` |

### Display

| Variable | Default |
| --- | --- |
| `II_THEME` | `default` |
| `II_CONFIG_DIR` | `~/.config/ii/` |
| `NO_COLOR` | (unset) |

### Logging

| Variable | Default |
| --- | --- |
| `RUST_LOG` | `info` |

Levels: `error`, `warn`, `info`, `debug`, `trace`

### Security / downloads

| Variable | Default | Description |
| --- | --- | --- |
| `II_ALLOW_HTTP` | (unset) | When set to `1`, `true`, `yes`, or `on`, permit plain HTTP download URLs for trusted local or air-gapped mirrors. Default is HTTPS only. |
| `II_INSTALL_SHA256` | (unset) | Used by `install.sh`: expected SHA-256 of the install script. When set, the script verifies itself before continuing. |

Network package sources (URL, AppImage, tar, git releases, repo metadata, GPG keys) go through the shared downloader, which:

1. Rejects non-HTTPS schemes by default
2. Uses TLS 1.2+ via reqwest (`https_only` unless `II_ALLOW_HTTP` is set)
3. Supports optional SHA-256 verification of downloaded files (`download_and_verify`)

Repository configuration also accepts only HTTPS URLs (see above).

**Install script and release integrity**

- `install.sh` fetches release assets over HTTPS (TLS 1.2+) and verifies archives against the release `SHA256SUMS` file.
- To verify `install.sh` itself: download it as a file, compare `sha256sum install.sh` to a trusted published hash, then run with `II_INSTALL_SHA256=<hash>` or after manual comparison.

```bash
RUST_LOG=debug ii htop
II_CACHE_DIR=/tmp/ii-cache ii htop
II_CACHE_MAX_CACHE_SIZE=10GB ii htop
```

---

<div align="center">

**[↑ Commands Reference](commands.md)** · **[Display & Themes →](display.md)**

</div>

Last reviewed: 2026-07-17


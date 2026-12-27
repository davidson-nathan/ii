# Configuration

TOML config in standard Linux directories. Filenames: `ii.conf` or `config.toml`.

## Directory structure

### User mode (default)

```
~/.config/ii/
├── ii.conf              # Main configuration
├── repos.d/             # Repository configs (.conf)
├── databases.json       # Registered databases and default selection
├── apps.d/              # App customizations (.conf)
├── user.d/              # User package configs
├── keyrings/            # GPG keys
└── build/

~/.local/share/ii/
├── ii.db                # Package/history database (SQLite)
├── ii.db-wal            # WAL journal (present while using the DB)
├── ii.db-shm            # WAL shared-memory index
└── journal/

~/.cache/ii/             # Downloads and metadata
```

### System mode (requires sudo)

```
/etc/ii/                 # Same layout as ~/.config/ii
/var/lib/ii/             # ii.db, journal
/var/cache/ii/
```

| Role | User mode | System mode |
| --- | --- | --- |
| Config root | `~/.config/ii/` | `/etc/ii/` |
| Repositories | `repos.d/` under config | same under `/etc/ii/` |
| Database | `~/.local/share/ii/ii.db` (+ optional `-wal`/`-shm`) | `/var/lib/ii/ii.db` (+ optional `-wal`/`-shm`) |
| Cache | `~/.cache/ii/` | `/var/cache/ii/` |
| Journal | `~/.local/share/ii/journal/` | `/var/lib/ii/journal/` |

Repo and app files use the `.conf` extension and TOML syntax. User paths follow XDG settings when configured. `II_DATABASE_PATH` overrides the standard database path. See [Database management](commands.md#database-management) for named databases.

## Main config (`ii.conf`)

```toml
loading_animation = "moving_dots"  # dots, moon, bar, rainbow, bouncing, typing, pacman, snake, moving_dots, random
dry_run = false
worker_user = "nobody"             # Privilege-dropped worker when running as root

[theme]
name = "default"                   # default | dark | light | monochrome

[output]
style = "polished"                 # polished (or default) | compact

[spinner]
theme = "ocean"                    # ocean | ember | mono
min_message_interval_ms = 500      # 50-10000

[git]
format_preference = "tar.gz"

[cache]
directory = ""                     # Empty = XDG default
download_ttl = "7d"                # 7d, 24h, 30m, 3600s
git_metadata_ttl = "1h"
repo_metadata_ttl = "6h"
auto_cleanup = true
auto_cleanup_threshold = "500MB"
max_cache_size = "2GB"

# Optional blocklist. Empty or omitted = no restrictions.
[policy]
banned_packages = []               # Exact names or globs: "steam", "*-nightly"
banned_paths = []                  # Install path prefixes
```

`polished` is the default presentation. Set `style = "compact"` to use concise
headings and lowercase error labels. The legacy `default` value is accepted as
an alias for `polished`. Invalid output styles stop configuration loading with
an error that names the accepted values.

### Package policy (`[policy]`)

The policy checks installs and updates before modifying the system. Banned names may include type prefixes such as `deb:steam` or slots such as `app@1.0`. Matching operations are rejected.

```toml
[policy]
banned_packages = ["steam", "telegram-desktop", "*-nightly"]
banned_paths = ["/opt/restricted", "/tmp/ii-banned"]
```

| Field | Meaning |
| --- | --- |
| `banned_packages` | Names that must not install or update. Simple `*` globs supported. |
| `banned_paths` | Path prefixes; install targets under them are rejected. |

## Repository configuration

Individual `.conf` files in `repos.d/`. **HTTPS URLs only**.

### DEB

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

### RPM

```toml
name = "fedora-repo"
url = "https://download.fedoraproject.org/pub/fedora/linux/releases"
enabled = true

[rpm]
type = "rpm"
key_url = "https://example.com/keys/rpm.asc"  # optional
```

### Tarball

```toml
name = "my-apps"
url = "https://example.com/tarballs"
enabled = true

[tarball]
type = "tarball"
archive_type = "tar.gz"        # default: tar.gz
install_path = "/opt/my-apps"  # default: /usr/local
```

### ZST

```toml
name = "arch-repo"
url = "https://example.com/arch/packages"
enabled = true

[zst]
type = "zst"
arch = "x86_64"  # default: x86_64
```

## App configuration

Per-package files in `apps.d/`:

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

### System services

When an installed package includes an eligible systemd service, ii prompts
to enable and start it. This requires sudo. Use `--yes` to accept the prompt
automatically. Service enablement failures do not roll back the installation.

### Hook environment

| Variable | Description |
| --- | --- |
| `II_INSTALL_DIR` | Installation directory |
| `II_HOOK_TYPE` | `pre` or `post` |

Hooks run on initial install and on updates.

## Priority order

Highest wins:

1. CLI flags (`ii --theme dark --output-style compact --cache-dir /path`)
2. Environment variables for cache settings
3. Config files (`ii.conf`, then `config.toml`)
4. Built-in defaults

For themes, configuration files override `II_THEME`. Cache environment
variables override configuration files.

## Environment variables

### Cache

| Variable | Default |
| --- | --- |
| `II_CACHE_DIR` | `~/.cache/ii/` |
| `II_CACHE_DOWNLOAD_TTL` | `7d` |
| `II_CACHE_GIT_METADATA_TTL` | `1h` |
| `II_CACHE_REPO_METADATA_TTL` | `6h` |
| `II_CACHE_AUTO_CLEANUP` | `true` |
| `II_CACHE_AUTO_CLEANUP_THRESHOLD` | `500MB` |
| `II_CACHE_MAX_CACHE_SIZE` | `2GB` |

### Display and paths

| Variable | Default |
| --- | --- |
| `II_THEME` | `default` |
| `II_DATABASE_PATH` | Standard database path |
| `NO_COLOR` | (unset) |

Use `--verbose` for informational diagnostics or `--debug` for debug logging. User paths follow XDG directory settings when configured.

### Security / downloads

| Variable | Default | Description |
| --- | --- | --- |
| `II_ALLOW_HTTP` | unset | Set `1`/`true`/`yes`/`on` to allow plain HTTP (trusted local or air-gapped mirrors only). Default is HTTPS only. |
| `II_INSTALL_SHA256` | unset | Expected SHA-256 of `install.sh` for self-verify before continuing. |

Downloads require HTTPS by default. Remote URL and AppImage installs require
a checksum. Repository URLs must use HTTPS. See
[Signing and verification](../signing-keys.md).

```bash
ii --debug status
II_CACHE_DIR=/tmp/ii-cache ii status
II_CACHE_MAX_CACHE_SIZE=10GB ii status
```

## Validate configuration

Run `ii config check` to validate `ii.conf` and `config.toml` in the selected
mode. Unknown keys produce warnings; invalid values produce a nonzero exit
status. The check is read-only.

[Documentation index](../README.md)

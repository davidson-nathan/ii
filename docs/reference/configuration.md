# Configuration

TOML config in standard Linux directories. Filenames: `ii.conf` or `config.toml`.

## Directory structure

### User mode (default)

```
~/.config/ii/
├── ii.conf              # Main configuration
├── repos.d/             # Repository configs (.conf)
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

Repo and app files use `.conf` extension and TOML syntax.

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

Pre-flight checks on install and update, before any system mutation. Banned names (including type prefixes like `deb:steam` or slots like `app@1.0`) hard-fail. Empty policy has no overhead.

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

### Service-dependent packages

After install, ii inspects **files the package already shipped** (no extra app config required).

**Native / cross-format (DEB, RPM, ZST)**

1. List package files via the host PM (`dpkg -L` / `rpm -ql` / `pacman -Ql`)
2. Keep units under `*/systemd/system/*.service`
3. Keep long-running daemons with an `[Install]` section; skip oneshots, templates (`@`), and units without `[Install]`

**Extract-based (tar, git, url, AppImage)**

Same unit rules; walk the extract tree for shipped `.service` files.

**Interactive enable**

If a suitable unit is found and inactive, ii asks:

```text
:: Enable and start 'mullvad-daemon.service' for 'mullvad-vpn'? (requires sudo) [Y/n]
```

- **Yes** (default): `systemctl enable --now` (with `sudo` when not root). Units only in an extract tree are copied to `/etc/systemd/system/` first.
- **No**: install finishes without enabling.
- `-y` / `--yes`: auto-accepts enable. `--non-interactive` fails if a prompt would be required.

Enable failures are warnings; they do not roll back the install.

### Hook environment

| Variable | Description |
| --- | --- |
| `II_INSTALL_DIR` | Installation directory |
| `II_HOOK_TYPE` | `pre` or `post` |

Hooks run on initial install and on updates.

## Priority order

Highest wins:

1. CLI flags (`ii --theme dark --output-style compact --cache-dir /path`)
2. Environment variables (`II_THEME=dark`)
3. Config file (`ii.conf`)
4. Built-in defaults

For example, this command uses compact output for one run and prints the
version to stdout:

```bash
ii --output-style compact version
```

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
| `II_CONFIG_DIR` | `~/.config/ii/` |
| `NO_COLOR` | (unset) |
| `RUST_LOG` | `info` |

Log levels: `error`, `warn`, `info`, `debug`, `trace`.

### Security / downloads

| Variable | Default | Description |
| --- | --- | --- |
| `II_ALLOW_HTTP` | unset | Set `1`/`true`/`yes`/`on` to allow plain HTTP (trusted local or air-gapped mirrors only). Default is HTTPS only. |
| `II_INSTALL_SHA256` | unset | Expected SHA-256 of `install.sh` for self-verify before continuing. |

Network sources (URL, AppImage, tar, git releases, repo metadata, GPG keys) use the shared downloader:

1. Reject non-HTTPS schemes by default
2. TLS 1.2+ via reqwest (`https_only` unless `II_ALLOW_HTTP`)
3. Optional SHA-256 verification of downloaded files

Repository config accepts only HTTPS URLs.

**Install script integrity**

- `install.sh` fetches release assets over HTTPS and verifies archives against release `SHA256SUMS`.
- To verify the script itself: download it, compare `sha256sum install.sh` to a trusted hash, then run with `II_INSTALL_SHA256=<hash>` or after manual comparison.

```bash
RUST_LOG=debug ii htop
II_CACHE_DIR=/tmp/ii-cache ii htop
II_CACHE_MAX_CACHE_SIZE=10GB ii htop
```

---

| Previous | Next |
| :--- | ---: |
| [Commands](commands.md) | [Display and themes](display.md) |

## Validate configuration

Run `ii config check` to read and validate both `ii.conf` and `config.toml` in the selected configuration mode. The check is read-only: it does not create configuration directories, logs, or databases. Unknown keys are warnings. Invalid TOML, types, enum values, policy values, and cache sizes or durations are errors. The command exits zero for warnings-only or clean results and non-zero for errors.

Last reviewed: 2026-07-29

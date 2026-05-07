# Git Release Installation

Install release assets directly from GitHub and GitLab repositories.

## Overview

ii downloads and installs release binaries with automatic platform detection:

| Platform | URL Format |
| --- | --- |
| GitHub | `git:https://github.com/OWNER/REPO` |
| GitLab | `git:https://gitlab.com/GROUP/PROJECT` |

```bash
# Latest release
ii git:https://github.com/sharkdp/bat

# Specific version
ii git:https://github.com/sharkdp/bat --version v0.26.1

# Pre-release
ii git:https://github.com/OWNER/REPO --prerelease
```

## Asset Selection

ii automatically detects:
- **Architecture:** x86_64, aarch64, armv7l, armhf, i686
- **Libc:** gnu or musl
- **Format:** tar.gz, tar.xz, tar.bz2, tar.zst, zip, rpm, deb, AppImage

Override detection with flags:

```bash
# Prefer specific format
ii git:https://github.com/OWNER/REPO --format tar.gz

# Select asset by name or index
ii git:https://github.com/OWNER/REPO --asset "linux-amd64.tar.gz"
ii git:https://github.com/OWNER/REPO --asset 3

# Override architecture / libc
ii git:https://github.com/OWNER/REPO --arch aarch64
ii git:https://github.com/OWNER/REPO --libc musl
ii git:https://github.com/OWNER/REPO --arch armv7l --libc gnu
```

## Multi-Binary Packages

Some releases contain multiple binaries (language runtimes, toolchains). Choose how to install:

```bash
# Auto-detect: primary binary only (default)
ii git:https://github.com/nathansandev/tulipscript

# Specific component
ii git:https://github.com/nathansandev/tulipscript --component garden

# Full toolchain: all binaries
ii git:https://github.com/nathansandev/tulipscript --link-all
```

| Method | Use Case |
| --- | --- |
| Auto-detect | End users installing an application |
| `--component` | Installing one tool from a suite |
| `--link-all` | Language developers needing all tools |

## Slots

Keep multiple versions side-by-side:

```bash
# Install different versions in different slots
ii git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0
ii git:https://github.com/jesseduffield/lazygit --slot v0.61

# Run specific versions
ii run lazygit        # default (latest)
ii run lazygit@v0.60  # older
ii run lazygit@v0.61  # newer
```

> Slot support applies to tar/AppImage assets only. DEB/RPM assets go through the native package manager and don't support slots.

## Desktop Integration

```bash
ii git:https://github.com/OWNER/REPO --desktop   # Create app launcher entry
ii git:https://github.com/OWNER/REPO --cli        # Skip app launcher entry
ii git:https://github.com/OWNER/REPO              # Ask interactively (default)
```

## Installation Paths

| Context | App Directory | Launcher |
| --- | --- | --- |
| User (non-root) | `~/.local/share/ii/apps/<package>` | `~/.local/bin/<package>` |
| Root/System | `/opt/ii/apps/<package>` | `/usr/local/bin/<package>` |

## Caching

Git metadata is cached at `<cache_dir>/git-metadata/`:

```bash
ii cleanup --git               # Clear git metadata cache
ii cleanup --expired --git     # Clear expired only
```

Cache TTL is configurable — see [Configuration → Cache](../configuration.md).

## Updating

```bash
# Reinstall latest
ii git:https://github.com/OWNER/REPO

# Update specific slot
ii git:https://github.com/OWNER/REPO --slot nightly

# Update all git packages
ii update git:
```

## Rate Limiting

GitHub API has rate limits for unauthenticated requests. If you hit them:

```bash
export GITHUB_TOKEN="your_token_here"
```

For private GitLab repositories:

```bash
export GITLAB_TOKEN="your_token_here"
```

## Troubleshooting

**No suitable asset found:**

```bash
# Preview available assets
ii search git:https://github.com/OWNER/REPO

# Manually specify
ii git:https://github.com/OWNER/REPO --asset "asset-name.tar.gz"
ii git:https://github.com/OWNER/REPO --format tar.xz
```

**Wrong architecture detected:**

```bash
ii git:https://github.com/OWNER/REPO --arch aarch64
```

## Examples

```bash
# bat — cat replacement
ii git:https://github.com/sharkdp/bat

# lazygit — terminal Git UI
ii git:https://github.com/jesseduffield/lazygit

# starship — cross-shell prompt
ii git:https://github.com/starship/starship --libc musl

# ripgrep — fast search
ii git:https://github.com/BurntSushi/ripgrep --cli
```

---

<div align="center">

**[← URL Installation](url-install.md)** · **[Tarball Packages →](tarball.md)**

</div>

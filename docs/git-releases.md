# Git Release Installation Guide

This guide covers installing release assets directly from GitHub and GitLab repositories. This is ideal for installing software that provides release binaries but may not have distribution packages.

## Overview

`ii` supports installing release assets directly from GitHub and GitLab with automatic platform detection:

| Platform | URL Format | Example |
|----------|------------|---------|
| GitHub | `git:https://github.com/OWNER/REPO` | `git:https://github.com/sharkdp/bat` |
| GitLab | `git:https://gitlab.com/GROUP/PROJECT` | Supported |

## Installation Syntax

```bash
# Install latest release
ii install git:https://github.com/OWNER/REPO

# Install specific version
ii install git:https://github.com/OWNER/REPO --version v1.2.3

# Install pre-release versions
ii install git:https://github.com/OWNER/REPO --prerelease
```

## Asset Selection

By default, `ii` automatically picks the best asset for your platform and architecture. You can override this behavior:

### Automatic Detection

`ii` detects:
- **Operating System**: Linux, macOS, Windows (via architecture)
- **Architecture**: x86_64, aarch64, armv7l, armhf, i686
- **Libc**: gnu or musl (Linux only)
- **Asset Format**: tar.gz, tar.xz, tar.bz2, rpm, deb, AppImage

### Manual Asset Selection

Override automatic detection with flags:

```bash
# Specify asset format
ii install git:https://github.com/OWNER/REPO --format tar.gz

# Select specific asset by name
ii install git:https://github.com/OWNER/REPO --asset "linux-amd64.tar.gz"

# Select asset by index (1-based, as shown in `ii search git:`)
ii install git:https://github.com/OWNER/REPO --asset 3

# Override architecture
ii install git:https://github.com/OWNER/REPO --arch aarch64

# Override libc
ii install git:https://github.com/OWNER/REPO --libc musl

# Override architecture and libc
ii install git:https://github.com/OWNER/REPO --arch armv7l --libc gnu
```

## Real-World Examples

### Example 1: Installing bat

bat is a `cat` replacement with syntax highlighting and Git integration:

```bash
# Install latest release
ii install git:https://github.com/sharkdp/bat

# Install specific version
ii install git:https://github.com/sharkdp/bat --version v0.26.1
```

### Example 2: Installing lazygit (with Slots)

lazygit is a terminal UI for Git. Use slots to keep multiple versions:

```bash
# Install latest in default slot
ii install git:https://github.com/jesseduffield/lazygit

# Install older version in a named slot
ii install git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0

# Install newer version in another slot
ii install git:https://github.com/jesseduffield/lazygit --slot v0.61

# Run specific versions
ii run lazygit        # latest
ii run lazygit@v0.60  # older
ii run lazygit@v0.61  # newer
```

### Example 3: Installing TulipScript (Language Runtime)

TulipScript provides multiple binaries in its release. Choose installation method:

```bash
# Auto-detect: installs the primary binary
ii install git:https://github.com/nathansandev/tulipscript

# Component: install only the package manager
ii install git:https://github.com/nathansandev/tulipscript --component garden

# Component: install only the language VM
ii install git:https://github.com/nathansandev/tulipscript --component soilvm

# Full toolchain: install all binaries
ii install git:https://github.com/nathansandev/tulipscript --link-all
```

### Example 4: Installing starship

starship is a cross-shell prompt customizable for any shell:

```bash
# Install latest release
ii install git:https://github.com/starship/starship

# Install with specific asset format
ii install git:https://github.com/starship/starship --format tar.gz

# Install for musl-based systems
ii install git:https://github.com/starship/starship --libc musl
```

### Example 5: Complex Asset Selection

For projects with multiple release assets:

```bash
# List available assets (search mode)
ii search git:https://github.com/OWNER/REPO

# Install with specific format
ii install git:https://github.com/OWNER/REPO --format AppImage

# Install specific asset by name
ii install git:https://github.com/OWNER/REPO --asset "x86_64-unknown-linux-gnu.tar.gz"

# Install with all options
ii install git:https://github.com/OWNER/REPO \
  --version v1.2.3 \
  --format tar.gz \
  --arch x86_64 \
  --libc gnu
```

## Slot Management

Git release installations support slots for version management:

```bash
# Install default version
ii install git:https://github.com/jesseduffield/lazygit

# Install specific version in a named slot
ii install git:https://github.com/jesseduffield/lazygit --slot v0.60 --version v0.60.0

# Run a specific slot
ii run lazygit@v0.60

# List all installed versions
ii run lazygit --list-slots
```

**Slot limitations:**
- **tar/AppImage assets**: Full slot support ✓
- **deb/rpm assets**: Slots not supported (native package manager limitation)

## Installation Paths

Git release installations follow the same paths as tarball packages:

| Context | App Directory | Launcher | Desktop Entry |
|---------|--------------|----------|---------------|
| User (non-root) | `~/.local/share/ii/apps/<package>` | `~/.local/bin/<package>` | `~/.local/share/applications/<package>.desktop` |
| Root/System | `/opt/ii/apps/<package>` | `/usr/local/bin/<package>` | `/usr/local/share/applications/<package>.desktop` |

## Component Installation

For packages containing multiple binaries (language runtimes, development tools):

### Auto-Detect (Default)
```bash
ii install git:https://github.com/nathansandev/tulipscript
# → Links the most important binary
```

### Component Selection
```bash
ii install git:https://github.com/nathansandev/tulipscript --component garden
# → Links only the specified binary
```

### Full Toolchain
```bash
ii install git:https://github.com/nathansandev/tulipscript --link-all
# → Links all executables from the package
```

See the [Tarball Installation Guide](tarball.md) for detailed component installation examples.

## Desktop Integration

Control desktop entry creation for GUI applications:

```bash
# Always create desktop entry
ii install git:https://github.com/obsidianmd/obsidian-releases --desktop

# Never create desktop entry (CLI-only)
ii install git:https://github.com/BurntSushi/ripgrep --cli

# Ask interactively (default)
ii install git:https://github.com/obsidianmd/obsidian-releases
```

## Caching

Git release metadata is cached to improve performance:

### Cache Location

```
<cache_dir>/git-metadata/
```

The cache directory is typically:
- **User**: `~/.cache/ii/git-metadata/`
- **System**: `/var/cache/ii/git-metadata/`

### Cache Management

```bash
# Clear Git metadata cache
ii cleanup --git

# Clear expired cache entries
ii cleanup --expired --git

# Clear all cache
ii cleanup --all
```

## Updating Git Installations

```bash
# Update to latest release (reinstall)
ii install git:https://github.com/OWNER/REPO

# Update specific slot
ii install git:https://github.com/OWNER/REPO --slot nightly
```

## Troubleshooting

### No Suitable Asset Found

If `ii` can't find a matching asset:

```bash
# Search to see available assets
ii search git:https://github.com/OWNER/REPO

# Manually specify asset
ii install git:https://github.com/OWNER/REPO --asset "asset-name.tar.gz"

# Try different format
ii install git:https://github.com/OWNER/REPO --format tar.xz
```

### Wrong Architecture Detected

```bash
# Override architecture detection
ii install git:https://github.com/OWNER/REPO --arch aarch64

# View detected architecture
ii info
```

### Rate Limiting (GitHub)

GitHub has rate limits for API calls. If you hit them:

```bash
# Use GitHub token to increase rate limit
export GITHUB_TOKEN="your_token_here"

# Or wait an hour for the limit to reset
```

### GitLab Private Repositories

For private GitLab repositories:

```bash
# Set GitLab token
export GITLAB_TOKEN="your_token_here"

ii install git:https://gitlab.com/GROUP/PRIVATE_PROJECT
```

## Advanced: Search Before Installing

Preview available releases and assets before installing:

```bash
# Search for package (shows latest release)
ii search git:https://github.com/OWNER/REPO

# Search with version filter
ii search git:https://github.com/OWNER/REPO --version v1.2.

# This shows:
# - Latest release version
# - Available assets
# - Asset indices for manual selection
```

## URL Format Details

### GitHub URLs

```bash
# Standard format
git:https://github.com/OWNER/REPO

# Examples
git:https://github.com/sharkdp/bat
git:https://github.com/BurntSushi/ripgrep
git:https://github.com/jesseduffield/lazygit
git:https://github.com/nathansandev/tulipscript
```

### GitLab URLs

GitLab is also supported. Nested groups are handled automatically:

```bash
# Standard format
git:https://gitlab.com/GROUP/PROJECT

# Nested groups (fully supported)
git:https://gitlab.com/GROUP/SUBGROUP/PROJECT
```

## Best Practices

1. **Use slots for testing**: Install stable and prerelease versions in different slots
2. **Pin versions for production**: Use `--version` for reproducible installs
3. **Use `--format` for consistency**: Specify format if multiple are available
4. **Search before installing**: Preview releases with `ii search git:`
5. **Use `--component` for minimal installs**: Install only what you need from large packages

## See Also

- [Cross-Distro Installation](cross-install.md) - For DEB/RPM packages from other distributions
- [Tarball Installation](tarball.md) - For tarball packages
- [Slots Guide](slots.md) - For version management with slots
- [Command Reference](commands.md) - Complete CLI documentation

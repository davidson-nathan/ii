# Cross-Distribution Installation

Install DEB and RPM packages on any Linux distribution.

## Overview

Cross-distribution installation lets you install packages from other distro formats:

| Type   | Format         | Source Distros         |
| ------ | -------------- | ---------------------- |
| `deb:` | `.deb`         | Debian, Ubuntu, Mint   |
| `rpm:` | `.rpm`         | Fedora, RHEL, openSUSE |
| `zst:` | `.pkg.tar.zst` | Arch, Manjaro          |

```bash
ii deb:firefox
ii rpm:google-chrome-stable
ii zst:package-name
```

## Smart Routing

When a package format matches the native package manager, ii installs it natively:

| System          | Package    | Behavior                         |
| --------------- | ---------- | -------------------------------- |
| Debian/Ubuntu   | `.deb`     | Installs via `dpkg/apt` natively |
| Fedora/RHEL     | `.rpm`     | Installs via `rpm/dnf` natively  |
| Arch/Manjaro    | `.zst`     | Installs via `pacman` natively   |
| Any other combo | Cross-type | Uses cross-distro conversion     |

## Adding Repositories

### DEB Repository

```bash
ii repo add deb mozilla https://packages.mozilla.org/apt \
  --dist mozilla --component main \
  --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg

# Verify the key fingerprint
gpg --show-keys --with-fingerprint ~/.config/ii/keyrings/mozilla.gpg

ii refresh
ii deb:firefox
```

### RPM Repository

```bash
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo

# If key auto-detection fails, provide it explicitly
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo \
  --key-url 'https://dl.google.com/linux/linux_signing_key.pub'

ii refresh
ii rpm:google-chrome-stable
```

## Installation Paths

Cross-distro packages are installed to ii-managed directories:

| Context         | App Directory                      | Launcher                   |
| --------------- | ---------------------------------- | -------------------------- |
| User (non-root) | `~/.local/share/ii/apps/<package>` | `~/.local/bin/<package>`   |
| Root/System     | `/opt/ii/apps/<package>`           | `/usr/local/bin/<package>` |

## Arch Linux Specifics

On Arch-based systems, DEB/RPM packages are converted using ii's internal PKGBUILD generator:

1. Package is extracted and analyzed
2. ii generates a PKGBUILD file internally
3. Package is built with `makepkg` (with proper privilege dropping)
4. Installed via `pacman -U`
5. File paths and desktop entries come from the package itself

**Prerequisites:**

```bash
sudo pacman -S base-devel
```

**Note:** DEB/RPM updates on Arch require `sudo` because they use `makepkg` + `pacman -U`. The package conversion is handled entirely by ii.

## Updating

```bash
# Update all cross-distro packages
sudo ii update deb:
sudo ii update rpm:

# Refresh repos + update (shortcut)
sudo ii deb:
sudo ii rpm:

# Full refresh + update
sudo ii ru
```

## Removing

```bash
sudo ii remove <package>
sudo ii remove <package> --all-slots
```

## Limitations

- **Slots:** DEB/RPM packages don't support slots (native package manager limitation)
- **DEB/RPM on Arch:** Updates require `sudo` (uses `makepkg` + `pacman -U`)
- **System integration:** DEB/RPM packages installed through native PM get better integration

---

<div align="center">

**[← Display & Themes](../display.md)** · **[URL Installation →](url-install.md)**

</div>

# Cross-Distribution Installation

Install DEB, RPM, and ZST packages on Arch Linux, or use native package installation on any distro.

## Overview

Cross-distribution installation handles packages from different distro formats. Behavior depends on the host system:

| Host System | Behavior |
| --- | --- |
| **Arch Linux** | Converts DEB/RPM → `.pkg.tar.zst` via internal PKGBUILD generator, installs with `pacman -U` |
| **Debian/Ubuntu** | Installs `.deb` packages natively via `dpkg/apt` |
| **Fedora/RHEL** | Installs `.rpm` packages natively via `dnf/rpm` |
| **openSUSE** | Installs `.rpm` packages natively via `zypper` |

All DEB/RPM/ZST operations **require `sudo`** because they use native package managers.

| Type | Format | Source Distros |
| --- | --- | --- |
| `deb:` | `.deb` | Debian, Ubuntu, Mint |
| `rpm:` | `.rpm` | Fedora, RHEL, openSUSE |
| `zst:` | `.pkg.tar.zst` | Arch, Manjaro |

```bash
sudo ii deb:firefox
sudo ii rpm:google-chrome-stable
sudo ii zst:package-name
```

## Smart Routing

When a package format matches the native package manager, ii installs it natively:

| System | Package | Behavior |
| --------------- | ---------- | -------------------------------- |
| Debian/Ubuntu | `.deb` | Installs via `dpkg/apt` natively |
| Fedora/RHEL | `.rpm` | Installs via `rpm/dnf` natively |
| Arch/Manjaro | `.zst` | Installs via `pacman` natively |
| Arch (DEB/RPM) | Cross-format | Converts to `.pkg.tar.zst` via internal PKGBUILD, installs with `pacman -U` |

> All routes require `sudo` because they delegate to native package managers.

## Adding Repositories

### DEB Repository

```bash
ii repo add deb mozilla https://packages.mozilla.org/apt \
  --dist mozilla --component main \
  --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg

# Verify the key fingerprint
gpg --show-keys --with-fingerprint ~/.config/ii/keyrings/mozilla.gpg

ii refresh
sudo ii deb:firefox
```

### RPM Repository

```bash
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo

# If key auto-detection fails, provide it explicitly
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo \
  --key-url 'https://dl.google.com/linux/linux_signing_key.pub'

ii refresh
sudo ii rpm:google-chrome-stable
```

## Installation Paths

DEB/RPM/ZST packages are installed via native package managers, so files go to the directories defined by each package — typically system directories like `/usr/bin`, `/usr/lib`, `/etc`, etc.

| System | Package Manager | File Locations |
| --- | --- | --- |
| Debian/Ubuntu | `dpkg/apt` | Package-defined system directories |
| Fedora/RHEL | `dnf/rpm` | Package-defined system directories |
| openSUSE | `zypper` | Package-defined system directories |
| Arch/Manjaro | `pacman` | Package-defined system directories |

> Unlike ii-managed installs (Git, URL, Tarball, AppImage), cross-distro packages do **not** go to `~/.local/share/ii/apps/`. The native package manager controls where files are placed.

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
```

Removal is handled by the native package manager (`apt`, `dnf`, `pacman`, `zypper`).

## Limitations

- **Slots:** DEB/RPM/ZST packages don't support slots (installed via native package managers: apt, dnf, pacman)
- **DEB/RPM on Arch:** Updates require `sudo` (uses `makepkg` + `pacman -U`)
- **System integration:** DEB/RPM packages installed through native PM get better integration

---

<div align="center">

**[← Display & Themes](../display.md)** · **[URL Installation →](url-install.md)**

</div>

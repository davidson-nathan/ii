# Cross-Distribution Installation

Install DEB, RPM, and ZST packages. Behavior depends on the host.

All DEB/RPM/ZST operations **require `sudo`** (native package managers).

## Host behavior

| Host | Behavior |
| --- | --- |
| **Arch Linux** | DEB/RPM → internal PKGBUILD → `.pkg.tar.zst` → `pacman -U` |
| **Debian/Ubuntu** | `.deb` via `dpkg`/`apt` |
| **Fedora/RHEL** | `.rpm` via `dnf`/`rpm` |
| **openSUSE** | `.rpm` via `zypper` |

| Type | Format | Source ecosystems |
| --- | --- | --- |
| `deb:` | `.deb` | Debian, Ubuntu, Mint |
| `rpm:` | `.rpm` | Fedora, RHEL, openSUSE |
| `zst:` | `.pkg.tar.zst` | Arch, Manjaro |

```bash
sudo ii deb:firefox
sudo ii rpm:google-chrome-stable
sudo ii zst:package-name
```

What you see for repo installs: resolve/search feedback, an install plan
(package, version, repo, asset), convert/build phases when the host needs them,
and `Installed <name> <version> (cross)`. Remove shows a path-aware plan before
confirm and ends with `Removed <name> (<type>)` plus a multi-package tally when
several packages are removed together.

## Smart routing

When the format matches the host PM, ii installs natively:

| System | Package | Behavior |
| --- | --- | --- |
| Debian/Ubuntu | `.deb` | `dpkg`/`apt` |
| Fedora/RHEL | `.rpm` | `rpm`/`dnf` |
| Arch/Manjaro | `.zst` | `pacman` |
| Arch | DEB/RPM | Convert via PKGBUILD, then `pacman -U` |

Foreign formats on non-Arch hosts are incomplete; see [backend status](../../dev/docs/backend-status.md).

## Add repositories

### DEB

```bash
ii repo add deb mozilla https://packages.mozilla.org/apt \
  --dist mozilla --component main \
  --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg

gpg --show-keys --with-fingerprint ~/.config/ii/keyrings/mozilla.gpg
ii refresh
sudo ii deb:firefox
```

### RPM

```bash
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo
# If key auto-detection fails:
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo \
  --key-url 'https://dl.google.com/linux/linux_signing_key.pub'

ii refresh
sudo ii rpm:google-chrome-stable
```

## Install paths

Files land where the **native package manager** places them (`/usr/bin`, `/usr/lib`, `/etc`, and so on). Not under `~/.local/share/ii/apps/`.

## Arch specifics

1. Extract and analyze the package
2. Generate PKGBUILD internally
3. Build with `makepkg` (privilege drop)
4. Install with `pacman -U`

```bash
sudo pacman -S base-devel
```

DEB/RPM updates on Arch need `sudo` (`makepkg` + `pacman -U`).

## Update and remove

```bash
sudo ii update deb:
sudo ii update rpm:
sudo ii deb:              # shortcut: refresh + update DEB
sudo ii rpm:
sudo ii ru

sudo ii remove <package>  # via apt / dnf / pacman / zypper
```

## Limitations

- **No slots**: native PMs do not support ii slots
- **Arch DEB/RPM updates**: require `sudo`
- **Foreign formats off Arch**: limited or not supported yet

---

| Previous | Next |
| :--- | ---: |
| [Permissions](../permissions.md) | [URL installation](url-install.md) |

Last reviewed: 2026-07-17

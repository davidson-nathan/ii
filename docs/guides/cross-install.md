# Cross-Distribution Installation

Install DEB, RPM, and ZST packages. Behavior depends on the host.

All DEB/RPM/ZST operations **require `sudo`** (native package managers).

## Source prefixes

| Prefix | Format | Source ecosystems |
| --- | --- | --- |
| `deb:` | `.deb` | Debian, Ubuntu, Mint |
| `rpm:` | `.rpm` | Fedora, RHEL, openSUSE |
| `zst:` | `.pkg.tar.zst` | Arch, Manjaro |

## Host behavior

When the format matches the host package manager, ii installs natively. Foreign formats follow the table below:

| Host | `.deb` | `.rpm` | `.zst` |
| --- | --- | --- | --- |
| Arch Linux | PKGBUILD → `makepkg` → `pacman -U` | same as DEB | native `pacman` |
| Debian/Ubuntu | native `dpkg`/`apt` | incomplete | incomplete |
| Fedora/RHEL | incomplete | native `dnf`/`rpm` | incomplete |
| openSUSE | incomplete | native `zypper` | incomplete |
| Alpine | not supported | not supported | not supported |

Full status: [backend status](../../dev/docs/backend-status.md).

## Usage

```bash
sudo ii deb:firefox
sudo ii rpm:google-chrome-stable
sudo ii zst:package-name
```

Install flow: **operation** (package, version, repo, asset) → convert/build (when needed) → install → `Installed <name> <version> (cross)`.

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

Files land where the native package manager places them (`/usr/bin`, `/usr/lib`, `/etc`, etc.). Not under `~/.local/share/ii/apps/`.

## Arch specifics

DEB/RPM on Arch converts via internal PKGBUILD:

1. Extract and analyze the package
2. Generate PKGBUILD internally
3. Build with `makepkg` (privilege drop)
4. Install with `pacman -U`

Requires `sudo pacman -S base-devel`.

## Update and remove

```bash
sudo ii update deb:
sudo ii update rpm:
sudo ii deb:                       # shortcut: refresh + update DEB
sudo ii rpm:
sudo ii update --all --refresh      # refresh + update all sources

sudo ii remove <package>           # via apt / dnf / pacman / zypper
```

## Limitations

- **No slots**: native PMs do not support ii slots
- **Arch DEB/RPM updates**: require `sudo` (`makepkg` + `pacman -U`)
- **Foreign formats off Arch**: limited or not supported yet

---

| Previous | Next |
| :--- | ---: |
| [Permissions](../reference/permissions.md) | [URL installation](url-install.md) |

Last reviewed: 2026-07-29

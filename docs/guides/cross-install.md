# Cross-Distribution Installation

Install DEB, RPM, and ZST packages. Behavior depends on the host.

Installing or removing DEB, RPM and ZST packages requires root privileges. Metadata refresh can run as the current user.

## Source prefixes

| Prefix | Format | Source ecosystems |
| --- | --- | --- |
| `deb:` | `.deb` | Debian, Ubuntu, Mint |
| `rpm:` | `.rpm` | Fedora, RHEL, openSUSE |
| `zst:` | `.pkg.tar.zst` | Arch, Manjaro |

## Host behavior

When the format matches the host package manager, ii installs natively. Foreign formats follow the table below:

| Host | `.deb` | `.rpm` | `.pkg.tar.zst` |
| --- | --- | --- | --- |
| Arch Linux | PKGBUILD → `makepkg` → `pacman -U` | same as DEB | native `pacman` |
| Debian/Ubuntu | native `dpkg`/`apt` | incomplete | incomplete |
| Fedora/RHEL | incomplete | native `dnf`/`rpm` | incomplete |
| openSUSE | incomplete | native `zypper` | incomplete |
| Alpine | not supported | not supported | not supported |

Foreign-format conversion is available for DEB and RPM packages on Arch. Other foreign-format combinations are limited or unsupported.

## Usage

```bash
sudo ii install deb:firefox
sudo ii install rpm:google-chrome-stable
sudo ii zst:package-name
```

## Add repositories

For system package operations, add and refresh the repository in system mode with sudo. Compare the key fingerprint with the operator’s trusted fingerprint before installing.

Use [Repository management](repo-management.md) to configure DEB and RPM sources. The CLI currently accepts `deb`, `rpm` and `tarball` for `ii repo add`. ZST repositories can be described in a [configuration file](../reference/configuration.md#zst).

### DEB

```bash
sudo ii repo add deb mozilla https://packages.mozilla.org/apt \
  --dist mozilla --component main \
  --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg

gpg --show-keys --with-fingerprint /etc/ii/keyrings/mozilla.gpg
sudo ii refresh
sudo ii install deb:firefox
```

### RPM

```bash
sudo ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo \
  --key-url 'https://dl.google.com/linux/linux_signing_key.pub'

sudo ii refresh
sudo ii install rpm:google-chrome-stable
```

## Install paths

The native package manager determines installation paths.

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
ii update --all --refresh           # refresh + update all sources

sudo ii remove <package>           # via apt / dnf / pacman / zypper
```

## Limitations

- **No slots**: native PMs do not support ii slots
- **Arch DEB/RPM updates**: require `sudo` (`makepkg` + `pacman -U`)
- **Foreign formats off Arch**: limited or not supported yet

[Documentation index](../README.md)

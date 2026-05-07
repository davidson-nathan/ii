# Repository Management

ii provides distro-aware repository management that respects each distribution's philosophy.

## Management Strategies

### Arch Linux / Manjaro / EndeavourOS

**Strategy:** Official repos only (read-only). ii does not allow adding or removing Arch repos.

```bash
# This will error on Arch:
ii repo add zst custom https://example.com
# Error: "Arch Linux only supports official repos"
```

Edit `/etc/pacman.conf` to disable repos. Use the AUR for user packages.

### Debian / Ubuntu / Linux Mint / Pop!_OS

**Strategy:** APT wrapper (`add-apt-repository`).

```bash
sudo ii repo add deb mozilla https://packages.mozilla.org/apt \
  --dist mozilla --component main \
  --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg

sudo ii repo remove mozilla
```

Requires `software-properties-common`.

### Fedora / RHEL / CentOS / Rocky / Alma

**Strategy:** DNF wrapper (`dnf config-manager`).

```bash
sudo ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo
sudo ii repo remove google-chrome
```

Requires `dnf-plugins-core`.

### openSUSE / SLES

**Strategy:** Zypper wrapper.

```bash
sudo ii repo add rpm my-repo https://example.com/opensuse/repo
sudo ii repo remove my-repo
```

## Cross-Distro Repositories

Cross-distro repositories are fully managed by ii regardless of host distribution:

```bash
ii repo add deb my-app https://example.com/deb-repo --dist stable --component main
ii repo add rpm my-rpm-app https://example.com/rpm-repo
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64'
```

Stored in `~/.config/ii/repos.d/`, managed independently from native repos.

## Commands

### List Repositories

```bash
ii repo list
```

### Search Packages

```bash
ii repo search <package>
```

### Remove Repository

```bash
ii repo remove <name>
```

### Sync Config → Database

```bash
ii repo sync
```

Adds new repos, updates changed repos, removes orphaned repos.

### Check Drift

```bash
ii repo status
```

Shows differences between config files and database without making changes.

## Key Principles

1. **User runs with sudo when needed** — ii does not use sudo internally
2. **Arch repos are read-only** — Arch's philosophy is official repos + AUR
3. **Native repos use native tools** — `add-apt-repository`, `dnf config-manager`, `zypper`
4. **Cross-distro repos are ii-managed** — stored in `~/.config/ii/repos.d/`

---

<div align="center">

**[← Slots & Versioning](slots.md)** · **[Permissions →](../permissions.md)**

</div>

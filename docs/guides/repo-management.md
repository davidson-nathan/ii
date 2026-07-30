# Repository Management

Distro-aware repo management. Cross-distro repos are always managed by ii.

## By distribution

### Arch / Manjaro / EndeavourOS

Official repos only (read-only). ii does not add or remove Arch repos.

```bash
# Errors on Arch:
ii repo add zst custom https://example.com
# Error: "Arch Linux only supports official repos"
```

Edit `/etc/pacman.conf` for official repos. Use AUR for user packages.

### Debian / Ubuntu / Mint / Pop!_OS

APT wrapper (`add-apt-repository`). Needs `software-properties-common`.

```bash
sudo ii repo add deb mozilla https://packages.mozilla.org/apt \
  --dist mozilla --component main \
  --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg
sudo ii repo remove mozilla
```

### Fedora / RHEL / CentOS / Rocky / Alma

DNF wrapper (`dnf config-manager`). Needs `dnf-plugins-core`.

```bash
sudo ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo
sudo ii repo remove google-chrome
```

### openSUSE / SLES

Zypper wrapper:

```bash
sudo ii repo add rpm my-repo https://example.com/opensuse/repo
sudo ii repo remove my-repo
```

## Cross-distro repositories

Managed by ii on any host, stored under `~/.config/ii/repos.d/` (or `/etc/ii/repos.d/` in system mode):

```bash
ii repo add deb my-app https://example.com/deb-repo --dist stable --component main
ii repo add rpm my-rpm-app https://example.com/rpm-repo
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64'
```

## Commands

```bash
ii repo list
ii repo search <package>
ii repo remove <name>
ii repo sync      # Apply config changes to database
ii repo status    # Drift report only
```

## Principles

1. **Caller supplies sudo** when needed; ii does not invoke sudo itself
2. **Arch official repos are read-only**
3. **Native repos use native tools** (`add-apt-repository`, `dnf config-manager`, `zypper`)
4. **Cross-distro repos are ii-managed** in `repos.d/`

---

| Previous |
| :--- |
| [Slots](slots.md) |

Last reviewed: 2026-07-29

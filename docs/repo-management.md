# Repository Management

ii provides distro-aware repository management that respects each distribution's philosophy.

## Management Strategies

### Arch Linux / Manjaro / EndeavourOS

**Strategy**: Official repos only (read-only)

Arch Linux manages repos through `/etc/pacman.conf`. ii does NOT allow adding or removing repos:

```bash
# This will error on Arch:
ii repo add zst custom https://example.com
# Error: "Arch Linux only supports official repos"
```

To disable a repo, edit `/etc/pacman.conf` directly. For user packages, use the AUR.

### Debian / Ubuntu / Linux Mint / Pop!_OS

**Strategy**: APT wrapper (uses `add-apt-repository`)

```bash
# Add a PPA
sudo ii repo add deb my-ppa ppa:user/ppa-name

# Add a DEB repository with GPG key
sudo ii repo add deb mozilla https://packages.mozilla.org/apt \
  --dist mozilla --component main \
  --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg

# Remove a repository
sudo ii repo remove deb my-ppa
```

ii uses `add-apt-repository` under the hood. Requires `software-properties-common` package.

### Fedora / RHEL / CentOS / Rocky / Alma

**Strategy**: DNF wrapper (uses `dnf config-manager`)

```bash
# Add a repo from URL
sudo ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo

# Remove a repository
sudo ii repo remove rpm google-chrome
```

ii uses `dnf config-manager` under the hood. Requires `dnf-plugins-core` package.

### openSUSE / SLES

**Strategy**: Zypper wrapper (uses `zypper`)

```bash
# Add a repository
sudo ii repo add rpm my-repo https://example.com/opensuse/repo

# Remove a repository
sudo ii repo remove rpm my-repo
```

## Cross-Distro Repositories

Cross-distro repositories are fully managed by ii regardless of the host distribution:

```bash
# Add a cross-distro DEB repo (works on any distro)
ii repo add deb my-app https://example.com/deb-repo --dist stable --component main

# Add a cross-distro RPM repo
ii repo add rpm my-rpm-app https://example.com/rpm-repo

# Add a tarball repo
ii repo add tarball vscode 'https://code.visualstudio.com/sha/download?build=stable&os=linux-x64'
```

Cross-distro repos are stored in `~/.config/ii/repos.d/` and managed independently from native repos.

## Listing Repositories

```bash
# List all configured repositories
ii repo list
```

## Synchronization

```bash
# Sync config files to database
ii repo sync

# Check drift between config and database
ii repo status
```

## Key Principles

1. **User runs with sudo when needed** - ii does NOT use sudo internally. The user runs `sudo ii repo add ...` when the operation requires elevated privileges, just like they would with `apt` or `dnf`.

2. **Arch repos are read-only** - Arch's philosophy is to use official repos and the AUR. ii respects this.

3. **Native repos use native tools** - On Debian, ii uses `add-apt-repository`. On Fedora, ii uses `dnf config-manager`. This ensures compatibility with the distro's existing repo management.

4. **Cross-distro repos are ii-managed** - Cross-distro repos are stored in ii's config directory and managed by ii directly.

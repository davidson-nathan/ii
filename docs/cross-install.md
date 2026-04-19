# Cross-Distribution Installation Guide

This guide covers installing distribution-specific packages (DEB and RPM) on any Linux distribution using `ii`. This feature enables you to install packages from different Linux distributions regardless of your system's native package manager.

## Overview

Cross-distribution installation allows you to install packages in formats different from your system's native package manager:

| Package Type | Format | Typical Distributions |
|-------------|--------|---------------------|
| `deb` | `.deb` | Debian, Ubuntu, Mint |
| `rpm` | `.rpm` | Fedora, RHEL, SUSE |

You can install using either the long or short syntax; both are equivalent:

```bash
# Short syntax (recommended)
ii install deb:package-name
ii install rpm:package-name

# Long syntax
ii cross install deb:package-name
ii cross install rpm:package-name
```

## Prerequisites

Before using cross-distribution installation, ensure you have the required tools installed:

```bash
# For Arch-based systems (required for conversion)
sudo ii run pacman -S base-devel bsdtar debtap

# For other systems, `ii` handles dependencies automatically
```

## Working with Repositories

Cross-distribution installation uses repositories configured in `ii`. You need to add a repository before installing packages from it.

### Adding a DEB Repository

DEB repositories host Debian/Ubuntu package files. You need to specify the distribution, component, and GPG key URL.

```bash
# Add DEB repository
ii repo add deb <name> <url> --dist <distribution> --component <component> --key-url <gpg-key-url>
```

**Example: Mozilla Firefox**

```bash
# Add Mozilla DEB repository
ii repo add deb mozilla https://packages.mozilla.org/apt \
  --dist mozilla \
  --component main \
  --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg

# Optionally verify the key fingerprint
gpg --show-keys --with-fingerprint ~/.config/ii/keyrings/mozilla.gpg
# Expected fingerprint: 35BAA0B33E9EB396F59CA838C0BA5CE6DC6315A3

# Refresh repository metadata
ii cross refresh

# Install Firefox
ii install deb:firefox
```

### Adding an RPM Repository

RPM repositories host Red Hat/Fedora package files. When adding an RPM repository, `ii` can parse standard `.repo` files to extract the base URL and GPG key location.

```bash
# Add RPM repository from .repo file
ii repo add rpm <name> <url>

# Or add with explicit GPG key
ii repo add rpm <name> <url> --key-url <gpg-key-url>
```

**Example: Google Chrome**

```bash
# Add Google Chrome RPM repository (ii parses the .repo file automatically)
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo

# If key auto-detection fails, find the GPG key manually
curl -fsSL https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo | grep '^gpgkey='

# Then add with explicit key URL if needed
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo --key-url 'https://dl.google.com/linux/linux_signing_key.pub'

# Refresh repository metadata
ii cross refresh

# Install Google Chrome
ii install rpm:google-chrome-stable
```

## Installation Paths

When installing DEB or RPM packages:

1. The package is converted to the native format (e.g., using `debtap` on Arch)
2. Installed via the native package manager
3. File paths and desktop entries come from the package itself

## Direct File Installation

You can also install local or remote package files directly without adding a repository:

```bash
# Install local .deb file
ii install ./package.deb

# Install local .rpm file
ii install ./package.rpm

# Install from URL
ii install 'https://example.com/package.deb'
ii install 'https://example.com/package.rpm'
```

## Real-World Examples

### Example 1: Installing Google Chrome (RPM)

Google Chrome provides an RPM repository for Fedora/RHEL-based distributions.

**Step 1: Add the repository**

```bash
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo
```

If the automatic key detection fails:

```bash
# Find the GPG key in the .repo file
curl -fsSL https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo | grep '^gpgkey='

# Add with explicit key URL
ii repo add rpm google-chrome https://dl.google.com/linux/chrome/rpm/stable/x86_64/google-chrome.repo --key-url 'https://dl.google.com/linux/linux_signing_key.pub'
```

**Step 2: Refresh metadata**

```bash
ii cross refresh
```

**Step 3: Install the package**

```bash
# Short syntax
ii install rpm:google-chrome-stable

# Long syntax
ii cross install rpm:google-chrome-stable
```

**Step 4: Launch Google Chrome**

```bash
google-chrome
```

### Example 2: Installing Firefox (DEB)

Mozilla provides an APT repository for Debian-based distributions.

**Step 1: Add the repository**

```bash
ii repo add deb mozilla https://packages.mozilla.org/apt --dist mozilla --component main --key-url https://packages.mozilla.org/apt/repo-signing-key.gpg
```

**Step 2: Verify the GPG key (recommended)**

```bash
gpg --show-keys --with-fingerprint ~/.config/ii/keyrings/mozilla.gpg
```

Expected fingerprint: `35BAA0B33E9EB396F59CA838C0BA5CE6DC6315A3`

**Step 3: Refresh metadata**

```bash
ii cross refresh
```

**Step 4: Install the package**

```bash
# Short syntax
ii install deb:firefox

# Long syntax
ii cross install deb:firefox
```

**Optional: Install a language pack**

```bash
# Install French Firefox
ii run apt-get install firefox-l10n-fr
```

## Repository Management

### List Repositories

```bash
ii repo list
```

### Remove a Repository

```bash
ii repo remove <name>
```

### Refresh All Repositories

```bash
ii cross refresh
```

## Limitations

**Slot support:**
- DEB/RPM packages: Slots are not supported (native package manager limitation)
- For version management, consider using tarball or Git release installations instead

**System integration:**
- DEB/RPM packages are installed through your native package manager
- This provides better system integration but limits `ii`'s management capabilities

## See Also

- [Tarball Installation Guide](tarball.md) - For universal tarball packages
- [Git Releases Guide](git-releases.md) - For installing from GitHub/GitLab
- [Configuration Guide](configuration.md) - For advanced configuration options

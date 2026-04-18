# Backend Architecture

## Overview

This document describes ii's backend architecture and how to choose the right backend for your needs.

## What You Need to Do

### For Most Users (Nothing Required)

If you're using ii with the default installation:

```bash
./install.sh
```

**You don't need to do anything.** The default behavior is identical to before:

- CLI-based execution continues to work
- All your commands work the same way
- No configuration changes needed

### For Users Who Built With `--features backend`

If you previously built with:

```bash
./install.sh --build --features backend
```

## Backend Types

### CLI Backend (Default)

The CLI backend executes package manager commands through the shell. This is the default and recommended for most users.

**Advantages:**
- No external dependencies
- Universal compatibility across all distributions
- Easy installation without compilation issues

**Usage:**
```bash
./install.sh --build
# or explicitly
./install.sh --build --features cli
```

### Native Library Backends

Native library backends provide direct bindings to package manager libraries for improved performance.

**Advantages:**
- 1.5-2x performance improvement
- Direct library integration

**Requirements:**
- System development libraries must be installed
- Platform-specific dependencies

**Usage:**
```bash
# Arch Linux (ALPM)
sudo pacman -S alpm-devel
./install.sh --build --features alpm

# Debian/Ubuntu (DPKG)
sudo apt install libdpkg-dev
./install.sh --build --features dpkg

# Fedora/RHEL (RPM)
sudo dnf install rpm-devel
./install.sh --build --features rpm
```

## Choosing a Backend

### CLI Backend (Recommended for Most Users)

Use the CLI backend when:
- You want maximum compatibility
- You don't want to install development libraries
- You're on a distribution without native library support

### Native Library Backend

Use native backends when:
- Performance is critical
- You can install the required development libraries
- You're on a supported distribution (Arch, Debian/Ubuntu, Fedora)

## Performance Comparison

| Backend | Performance | Memory | Compatibility |
|---------|-------------|--------|---------------|
| CLI | Baseline | ~50MB | 100% |
| Native | 1.5-2x faster | ~40-45MB | Requires system libraries |

## Common Issues

### "At least one backend feature must be enabled"

If you see this error when building from source, enable a backend:

```bash
# Enable CLI backend (recommended)
cargo build --features cli

# Or enable a native backend
cargo build --features alpm
```

### Build fails with library errors

If you try to use native backends without system libraries:

```bash
# Install required libraries first
# Arch: sudo pacman -S alpm-devel
# Debian: sudo apt install libdpkg-dev
# Fedora: sudo dnf install rpm-devel

# Then build
./install.sh --build --features alpm # or dpkg, rpm, etc.
```

## See Also

- [Backend Documentation](backends.md): Complete backend guide
- [Build Requirements](build-requirements.md): System dependencies
- [GitHub Issues](https://github.com/nathansandev/ii/issues): Report problems


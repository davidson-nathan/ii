# Build Requirements for Native Library Bindings

This document describes the development libraries required to build `ii` with native package manager library bindings.

## Overview

The `ii` package manager uses direct C library bindings for native package managers instead of output parsing. This provides better performance, type safety, and richer metadata.

## Required Libraries

| Library | Purpose | Package Manager |
|---------|---------|-----------------|
| `libalpm` | Arch Linux (pacman) | pacman |
| `libdpkg` | Debian/Ubuntu | dpkg |
| `librpm` | Fedora/RHEL/openSUSE | rpm |
| `libflatpak` | Flatpak | flatpak |
| `libarchive` | Archive handling | libarchive |
| `libzstd` | Zstd compression | zstd |

## Installation by Distribution

### Arch Linux

```bash
sudo pacman -S --needed base-devel pkgconf pacman pacman-contrib \
    libarchive zstd rpm flatpak dpkg
```

**Notes:**
- `base-devel` → compilers, make, pkg-config
- `pacman` → provides **libalpm**
- `pacman-contrib` → additional pacman utilities
- `rpm` → provides **librpm**
- `dpkg` → provides **libdpkg**

### Debian / Ubuntu

```bash
sudo apt update && sudo apt install -y \
    build-essential pkg-config \
    libdpkg-dev librpm-dev \
    libarchive-dev libzstd-dev \
    libflatpak-dev
```

**Notes:**
- `build-essential` → gcc, make, libc headers
- `libdpkg-dev` → **libdpkg**
- `librpm-dev` → **librpm**
- `libflatpak-dev` → **libflatpak**

### Fedora / RHEL

```bash
sudo dnf install -y \
    gcc gcc-c++ make pkgconf-pkg-config \
    rpm-devel libarchive-devel libzstd-devel \
    flatpak-devel dpkg-devel
```

**Notes:**
- `rpm-devel` → **librpm**
- `dpkg-devel` → **libdpkg**
- `flatpak-devel` → **libflatpak**

### openSUSE

```bash
sudo zypper install -y \
    gcc gcc-c++ make pkg-config \
    rpm-devel libarchive-devel libzstd-devel \
    libflatpak-devel dpkg-devel
```

**Notes:**
- `rpm-devel` → **librpm**
- `dpkg-devel` → **libdpkg**
- `libflatpak-devel` → **libflatpak**

## What You DON'T Need

### Flatpak Runtime

**The Flatpak runtime is NOT required** for building `ii`. You only need `libflatpak` for development.

| Purpose | Required |
|---------|----------|
| Link library (`libflatpak`) | ✅ Yes |
| Run Flatpak apps | ❌ No (runtime) |
| Build Flatpaks | ❌ No (flatpak-builder) |
| Develop `ii` | ✅ `libflatpak` only |

Flatpak runtimes are only for **running Flatpak applications**, not for library development.

## Feature Flags

The library bindings can be selectively enabled via Cargo features:

```toml
[features]
default = ["backend-alpm", "backend-flatpak"]
backend-alpm = []
backend-dpkg = []
backend-rpm = []
backend-flatpak = []
all-backends = ["backend-alpm", "backend-dpkg", "backend-rpm", "backend-flatpak"]
```

### Building with Specific Backends

```bash
# Build with all backends
cargo build --features all-backends

# Build with only ALPM (Arch)
cargo build --features backend-alpm

# Build with only DPKG (Debian)
cargo build --features backend-dpkg

# Build with only RPM (Fedora/openSUSE)
cargo build --features backend-rpm

# Build with only Flatpak
cargo build --features backend-flatpak
```

## Verification

After installing the development libraries, verify they are available:

```bash
# Check pkg-config can find the libraries
pkg-config --libs alpm
pkg-config --libs dpkg
pkg-config --libs rpm
pkg-config --libs flatpak
pkg-config --libs libarchive
pkg-config --libs libzstd
```

## Troubleshooting

### Library Not Found

If `pkg-config` cannot find a library:

1. Ensure the `-dev` or `-devel` package is installed
2. Check `PKG_CONFIG_PATH` environment variable
3. Verify the `.pc` file exists:
   ```bash
   find /usr -name "alpm.pc" 2>/dev/null
   ```

### Header Not Found

If compilation fails with header not found:

1. Install the development package (not just the runtime)
2. Check include paths:
   ```bash
   pkg-config --cflags alpm
   ```

### Linker Errors

If you get undefined symbol errors:

1. Ensure you're linking against the correct library
2. Check library paths:
   ```bash
   ldconfig -p | grep alpm
   ```

## Rust Toolchain

Ensure you have a recent Rust toolchain:

```bash
# Install rustup (recommended)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Or use distro packages
# Arch:
sudo pacman -S rust

# Debian/Ubuntu:
sudo apt install rustc cargo

# Fedora:
sudo dnf install rust cargo

# openSUSE:
sudo zypper install rust cargo
```

## Build Script

The project uses a `build.rs` script that automatically detects available libraries via `pkg-config`. This makes cross-distro development seamless.

See `build.rs` in the project root for implementation details.

## Next Steps

After installing dependencies:

1. Run `cargo build` to compile
2. Run `cargo test` to verify
3. Run `make check` for full validation

For implementation details of each library wrapper, see:
- [phase-2B-alpm.md](../dev/plans/unified-output-system/phase-2B-alpm.md)
- [phase-2B-dpkg.md](../dev/plans/unified-output-system/phase-2B-dpkg.md)
- [phase-2B-rpm.md](../dev/plans/unified-output-system/phase-2B-rpm.md)
- [phase-2B-flatpak.md](../dev/plans/unified-output-system/phase-2B-flatpak.md)

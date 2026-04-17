# Build Requirements

This document describes the requirements for building `ii` from source, including optional native library bindings for enhanced package manager integration.

## Default Build (CLI Backend)

The default build requires **only the Rust toolchain** and no additional development libraries. The CLI backend executes package manager commands as external processes and works universally across all supported distributions.

```bash
# Clone and build
git clone https://github.com/nathansandev/ii.git
cd ii
make build
```

### Minimum Requirements

| Requirement | Purpose |
|-------------|---------|
| Rust 1.70+ | Compiler and toolchain |
| cargo | Build system (included with Rust) |
| pkg-config | Library detection (usually pre-installed) |

### Rust Toolchain Installation

```bash
# Recommended: rustup
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Distribution packages (alternative)
# Arch:
sudo pacman -S rust

# Debian/Ubuntu:
sudo apt install rustc cargo

# Fedora:
sudo dnf install rust cargo

# openSUSE:
sudo zypper install rust cargo
```

## Optional: Native Library Bindings (Experimental)

Native library bindings provide direct FFI integration with package manager libraries as an alternative to CLI-based execution. These bindings are **experimental and not yet integrated** into the execution path. Building with these features compiles the bindings but the CLI backend remains active at runtime.

For current integration status, see the [Backend Architecture Status](../dev/docs/backend-status.md).

### Feature Flags

```toml
[features]
default = []

# Enable all native library bindings
backend = ["alpm", "dpkg", "rpm", "flatpak"]

# Individual bindings
alpm = []       # libalpm - Arch/Manjaro
dpkg = []       # libdpkg - Debian/Ubuntu
rpm = []        # librpm - Fedora/openSUSE
flatpak = []    # libflatpak - all distros
```

### Building with Native Bindings

```bash
# Build with all native bindings
cargo build --release --features backend

# Build with a specific binding
cargo build --release --features alpm

# Build with multiple bindings
cargo build --release --features "alpm,flatpak"
```

### Development Libraries by Distribution

#### Arch Linux

```bash
sudo pacman -S --needed base-devel pkgconf pacman pacman-contrib \
    libarchive zstd rpm flatpak dpkg
```

| Package | Provides |
|---------|----------|
| `base-devel` | Compilers, make, pkg-config |
| `pacman` | libalpm |
| `pacman-contrib` | Additional pacman utilities |
| `rpm` | librpm |
| `dpkg` | libdpkg |

#### Debian / Ubuntu

```bash
sudo apt update && sudo apt install -y \
    build-essential pkg-config \
    libdpkg-dev librpm-dev \
    libarchive-dev libzstd-dev \
    libflatpak-dev
```

| Package | Provides |
|---------|----------|
| `build-essential` | gcc, make, libc headers |
| `libdpkg-dev` | libdpkg |
| `librpm-dev` | librpm |
| `libflatpak-dev` | libflatpak |

#### Fedora / RHEL

```bash
sudo dnf install -y \
    gcc gcc-c++ make pkgconf-pkg-config \
    rpm-devel libarchive-devel libzstd-devel \
    flatpak-devel dpkg-devel
```

| Package | Provides |
|---------|----------|
| `rpm-devel` | librpm |
| `dpkg-devel` | libdpkg |
| `flatpak-devel` | libflatpak |

#### openSUSE

```bash
sudo zypper install -y \
    gcc gcc-c++ make pkg-config \
    rpm-devel libarchive-devel libzstd-devel \
    libflatpak-devel dpkg-devel
```

| Package | Provides |
|---------|----------|
| `rpm-devel` | librpm |
| `dpkg-devel` | libdpkg |
| `libflatpak-devel` | libflatpak |

## Verification

After installing development libraries, verify availability:

```bash
# Check pkg-config can locate each library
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

1. Ensure the `-dev` or `-devel` package is installed (not just the runtime package)
2. Check the `PKG_CONFIG_PATH` environment variable
3. Verify the `.pc` file exists:
   ```bash
   find /usr -name "alpm.pc" 2>/dev/null
   ```

### Header Not Found

If compilation fails with a missing header error:

1. Install the development package (not just the runtime library)
2. Check include paths:
   ```bash
   pkg-config --cflags alpm
   ```

### Linker Errors

If undefined symbol errors occur during linking:

1. Ensure the correct library version is installed
2. Check library paths:
   ```bash
   ldconfig -p | grep alpm
   ```

### Build Script

The project uses a `build.rs` script that configures linker flags for enabled native library features. The script only links libraries for features explicitly enabled via `--features`.

## Build Commands

| Command | Description |
|---------|-------------|
| `make build` | Build with default features (CLI backend only) |
| `make test` | Run test suite |
| `make check` | Full validation (lint, test, format) |
| `./install.sh -b` | Build and install from source |
| `./install.sh -b -f backend` | Build with native library bindings |

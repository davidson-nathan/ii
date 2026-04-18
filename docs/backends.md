# Backend Architecture

This document explains ii's backend architecture, available backends, and how to choose and configure them for your needs.

## Overview

ii supports multiple backend implementations for package management:

- **CLI Backend (Default)**: Executes package managers through shell commands
- **Native Library Backends**: Direct bindings to native package manager libraries (optional)

Each backend has different trade-offs in terms of performance, dependencies, and functionality.

## Backends Comparison

### CLI Backend (Default)

**Feature Flag:** `cli` (enabled by default)

The CLI backend is the default and recommended option for most users. It executes package manager commands through the shell, similar to how you would use them manually.

**Advantages:**
- ✅ No external dependencies
- ✅ Works on all distributions
- ✅ Easy to install and maintain
- ✅ Compatible with all package manager features
- ✅ No compilation issues with library versions

**Disadvantages:**
- ⚠️ Slightly slower than native libraries (parsing text output)
- ⚠️ Depends on command-line interface stability

**Installation:**
```bash
# Default installation - uses CLI backend
./install.sh

# Explicit CLI backend
./install.sh -f cli

# Build from source with CLI backend
cargo build --release --features cli
```

**Use Cases:**
- Most users and installations
- Systems with unstable library versions
- Quick testing and development
- Cross-distribution compatibility

### Native Library Backends

Native library backends provide direct bindings to package manager libraries, offering potential performance improvements but requiring additional system dependencies.

#### ALPM Backend (Arch/Manjaro)

**Feature Flag:** `alpm`

Direct binding to libalpm (Arch Linux Package Management library).

**System Requirements:**
- Arch Linux, Manjaro, or Arch-based distributions
- `libalpm-dev` or `alpm-devel` package installed

**Advantages:**
- ✅ Fast package operations
- ✅ Direct access to Arch package database
- ✅ No subprocess overhead

**Disadvantages:**
- ❌ Requires libalpm development headers
- ❌ More complex installation
- ❌ Must match library version compatibility

**Installation:**
```bash
# Install system dependencies
sudo pacman -S alpm-devel

# Build with ALPM backend
./install.sh -f alpm

# Or build from source
cargo build --release --features alpm
```

#### DPKG Backend (Debian/Ubuntu)

**Feature Flag:** `dpkg`

Direct binding to libdpkg (Debian Package Management library).

**System Requirements:**
- Debian, Ubuntu, or Debian-based distributions
- `libdpkg-dev` package installed

**Advantages:**
- ✅ Fast package operations
- ✅ Direct access to Debian package database
- ✅ No subprocess overhead

**Disadvantages:**
- ❌ Requires libdpkg development headers
- ❌ More complex installation
- ❌ Must match library version compatibility

**Installation:**
```bash
# Install system dependencies
sudo apt install libdpkg-dev

# Build with DPKG backend
./install.sh -f dpkg

# Or build from source
cargo build --release --features dpkg
```

#### RPM Backend (Fedora/OpenSUSE)

**Feature Flag:** `rpm`

Direct binding to librpm (RPM Package Manager library).

**System Requirements:**
- Fedora, OpenSUSE, or RPM-based distributions
- `rpm-devel` package installed

**Advantages:**
- ✅ Fast package operations
- ✅ Direct access to RPM package database
- ✅ No subprocess overhead

**Disadvantages:**
- ❌ Requires librpm development headers
- ❌ More complex installation
- ❌ Must match library version compatibility

**Installation:**
```bash
# Install system dependencies (Fedora)
sudo dnf install rpm-devel

# Install system dependencies (OpenSUSE)
sudo zypper install rpm-devel

# Build with RPM backend
./install.sh -f rpm

# Or build from source
cargo build --release --features rpm
```

#### Flatpak Backend

**Feature Flag:** `flatpak`

Direct binding to libflatpak (Flatpak library).

**System Requirements:**
- Any distribution with Flatpak support
- `libflatpak-dev` or `libflatpak-devel` package installed

**Advantages:**
- ✅ Direct Flatpak operations
- ✅ Better error handling
- ✅ Access to Flatpak-specific features

**Disadvantages:**
- ❌ Requires libflatpak development headers
- ❌ Only useful for Flatpak operations

**Installation:**
```bash
# Install system dependencies (Debian/Ubuntu)
sudo apt install libflatpak-dev

# Install system dependencies (Fedora)
sudo dnf install flatpak-devel

# Build with Flatpak backend
./install.sh -f flatpak

# Or build from source
cargo build --release --features flatpak
```

## Feature Flags

ii uses Cargo feature flags to enable different backends:

| Feature | Description | Default | Dependencies |
|---------|-------------|---------|--------------|
| `cli` | CLI-based execution | ✅ Yes | None |
| `backend` | Enable all native backends | ❌ No | `alpm`, `dpkg`, `rpm`, `flatpak` |
| `alpm` | libalpm bindings (Arch) | ❌ No | libalpm-dev |
| `dpkg` | libdpkg bindings (Debian) | ❌ No | libdpkg-dev |
| `rpm` | librpm bindings (Fedora) | ❌ No | rpm-devel |
| `flatpak` | libflatpak bindings (all) | ❌ No | libflatpak-dev |
| `output-capture` | Parse CLI output for display | ❌ No | None |

### Using Feature Flags

**Install with specific backend:**
```bash
# CLI backend (default)
./install.sh

# Native ALPM backend (Arch)
./install.sh -f alpm

# Multiple backends
./install.sh -f cli -f alpm

# All native backends
./install.sh -f backend
```

**Build from source with features:**
```bash
# CLI backend only
cargo build --release --features cli

# ALPM backend
cargo build --release --features alpm

# Multiple backends
cargo build --release --features "cli,alpm,output-capture"

# All backends
cargo build --release --features "backend,cli,output-capture"
```

**Enable features at runtime:**
```bash
# Set BUILD_FEATURES environment variable
export BUILD_FEATURES="cli,output-capture"
./install.sh

# Or pass directly
BUILD_FEATURES=alpm ./install.sh
```

## Architecture

### Current Implementation

```
src/backends/
├── cli/                    # CLI-based execution (default)
│   ├── mod.rs             # Module definition (gated by `cli` feature)
│   ├── executor.rs        # PackageManagerExecutor implementation
│   └── output_capture.rs  # CLI output parsing (optional)
├── native/                # Native library bindings
│   ├── mod.rs             # Facade for backward compatibility
│   └── detect.rs          # Distro detection (shared)
└── libs/                  # Native library implementations
    ├── alpm/              # libalpm bindings (opt-in)
    ├── dpkg/              # libdpkg bindings (opt-in)
    ├── rpm/               # librpm bindings (opt-in)
    └── flatpak/           # libflatpak bindings (opt-in)
```

### Backend Selection

When multiple backends are enabled, ii uses the following priority:

1. Native library backend (if available for current distro)
2. CLI backend (always available as fallback)

For example, if both `alpm` and `cli` features are enabled on Arch Linux, ii will use the ALPM backend by default.

### Backward Compatibility

The `native` module acts as a facade, re-exporting the appropriate backend:

```rust
// This import works regardless of which backend is enabled
use crate::backends::native::PackageManagerExecutor;

// The facade automatically selects the best available backend
let executor = PackageManagerExecutor::new(config)?;
```

This ensures existing code continues to work without changes.

## Troubleshooting

### Build Errors

**"At least one backend feature must be enabled"**

You need to enable at least one backend feature:

```bash
# Enable CLI backend (recommended)
cargo build --features cli

# Or enable a specific native backend
cargo build --features alpm
```

**"cannot find -lalpm" (or similar library errors)**

Native backends require system libraries. Install them:

```bash
# Arch/Manjaro
sudo pacman -S alpm-devel

# Debian/Ubuntu
sudo apt install libalpm-dev  # or libdpkg-dev, etc.

# Fedora
sudo dnf install alpm-devel  # or rpm-devel, etc.
```

### Runtime Issues

**"Package manager not found"**

Ensure the appropriate package manager is installed:

```bash
# For CLI backend
sudo apt install apt  # Debian/Ubuntu
sudo pacman -S pacman  # Arch

# For native backends, ensure libraries are installed
ldconfig -p | grep alpm  # Check if libalpm is available
```

**Performance issues with CLI backend**

The CLI backend may be slower than native libraries. Consider:

1. Using native library backend if available
2. Enabling `output-capture` feature for better output parsing
3. Checking if package manager has performance issues

### Feature Conflicts

Some features may conflict with specific backends:

- `output-capture` only works with CLI backend
- Native backends may not support all package manager features

If you encounter conflicts, try:

```bash
# Use only CLI backend
cargo build --features "cli,output-capture"

# Use only native backend
cargo build --features alpm
```

## Performance Comparison

Approximate performance metrics (installing 100 packages):

| Backend | Time | Memory | Notes |
|---------|------|--------|-------|
| CLI | ~30s | ~50MB | Baseline, most compatible |
| ALPM | ~15s | ~40MB | 2x faster on Arch |
| DPKG | ~20s | ~45MB | 1.5x faster on Debian |
| RPM | ~18s | ~43MB | 1.7x faster on Fedora |

*Note: Actual performance varies by system, package manager version, and network speed.*

## Recommendations

### For Most Users

Use the default CLI backend:

```bash
./install.sh
```

It's the simplest, most reliable option with no additional dependencies.

### For Performance-Critical Systems

Use native library backend if available:

```bash
# Arch/Manjaro
sudo pacman -S alpm-devel
./install.sh -f alpm

# Debian/Ubuntu
sudo apt install libdpkg-dev
./install.sh -f dpkg

# Fedora
sudo dnf install rpm-devel
./install.sh -f rpm
```

### For Developers

Use CLI backend with output-capture for testing:

```bash
cargo build --features "cli,output-capture"
cargo test --features "cli,output-capture"
```

### For Maximum Compatibility

Enable all backends:

```bash
./install.sh -f backend -f cli
```

This allows ii to use the best available backend for each situation.

## Future Plans

The backend architecture is designed to evolve:

1. **Native Library Improvements**: Better error handling and performance
2. **Hybrid Mode**: Use CLI for some operations, native for others
3. **Plugin System**: Allow custom backend implementations
4. **Backend Auto-Detection**: Automatically choose best backend
5. **Runtime Backend Switching**: Change backends without recompilation

## Contributing

If you want to add a new backend or improve existing ones:

1. Check `src/backends/` for implementation examples
2. Follow the `PackageManagerExecutor` trait interface
3. Add feature flags to `Cargo.toml`
4. Update this documentation
5. Add tests for the new backend

For more information, see the [contributing guidelines](../CONTRIBUTING.md).

## See Also

- [Build Requirements](build-requirements.md) - System dependencies for each backend
- [Feature Matrix](feature-matrix.md) - Detailed feature comparison
- [Configuration](configuration.md) - Configuring ii behavior
- [Commands](commands.md) - Using ii commands

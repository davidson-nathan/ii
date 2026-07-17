//! Native package manager backend.
//!
//! # Naming
//!
//! Historically this module was the entry point for "native" package management.
//! Today the **default** implementation is the CLI package-manager backend
//! (`crate::backends::cli`), which shells out to `apt`, `pacman`, `dnf`, `zypper`,
//! and similar tools. This module is a **compatibility facade** that re-exports
//! that CLI executor and owns shared distro detection (`detect`).
//!
//! Optional **FFI / native-library** backends live under `crate::backends::libs`
//! and are enabled with features such as `alpm`, `dpkg`, `rpm`, and `flatpak`.
//! Those bind to libraries (libalpm, libdpkg, librpm, libflatpak) instead of
//! shelling out. They are not the default and are not re-exported here unless
//! a future facade wires them behind a feature flag.
//!
//! | Concept | Module | Feature |
//! |---|---|---|
//! | Default PM execution (shell-out) | `backends::cli` | `cli` (default) |
//! | Distro detection | `backends::native::detect` | always |
//! | libalpm / libdpkg / librpm / libflatpak | `backends::libs::*` | `alpm`, `dpkg`, `rpm`, `flatpak` |

pub mod detect;

// Re-export CLI backend for backward compatibility
#[cfg(feature = "cli")]
pub use crate::backends::cli::PackageManagerExecutor;

// Ensure at least one backend is enabled
#[cfg(not(any(
    feature = "cli",
    feature = "alpm",
    feature = "dpkg",
    feature = "rpm",
    feature = "flatpak"
)))]
compile_error!("At least one backend feature must be enabled (cli, alpm, dpkg, rpm, or flatpak)");

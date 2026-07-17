//! CLI-based package manager backend (default).
//!
//! This is the **default** package-manager execution path: shell out to the
//! host tools (`apt`, `pacman`, `dnf`, `zypper`, `apk`, …) via
//! [`PackageManagerExecutor`]. No native library dependencies are required.
//!
//! Distro detection is shared with `crate::backends::native::detect`.
//! For optional FFI backends (libalpm, libdpkg, librpm, libflatpak), see
//! `crate::backends::libs` and the `alpm` / `dpkg` / `rpm` / `flatpak` features.
//! The `native` module re-exports this CLI executor as a compatibility facade.

// Re-export detect module from native (shared functionality)
pub use crate::backends::native::detect;

pub mod executor;

/// Output capture module - Parse CLI output for structured display
#[cfg(feature = "output-capture")]
pub mod output_capture;

pub use executor::PackageManagerExecutor;

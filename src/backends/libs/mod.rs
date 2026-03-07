//! Backend library wrappers
//!
//! This module contains FFI bindings to native package manager libraries.
//!
//! Note: The alpm feature requires libalpm to be installed on the system.
//! Note: The dpkg feature requires libdpkg to be installed on the system.
//! Note: The flatpak feature requires libflatpak to be installed on the system.
//! Note: The rpm feature requires librpm to be installed on the system.

#[cfg(feature = "alpm")]
pub mod alpm;

#[cfg(feature = "dpkg")]
pub mod dpkg;

#[cfg(feature = "flatpak")]
pub mod flatpak;

#[cfg(feature = "rpm")]
pub mod rpm;

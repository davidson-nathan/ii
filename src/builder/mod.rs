//! Package builder module
//!
//! This module provides functionality for building packages from source
//! using makepkg on Arch Linux.

pub mod arch_deps;
pub mod makepkg;
pub mod pkgbuild;

pub use arch_deps::{map_foreign_deps_for_arch, ForeignDepSource};
pub use makepkg::MakepkgBuilder;

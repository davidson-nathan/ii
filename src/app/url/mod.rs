//! URL-based package installation module
//!
//! This module handles installing packages from direct URLs without automatic updates.
//! Designed for installing specific/older versions in custom slots.
//!
//! Interactive prompts (honored for url: installs):
//! - A prompt asks whether to create a .desktop launcher entry (default: yes).
//! - A prompt asks whether to fix chrome-sandbox permissions when needed (default: yes).
//! - AppImage files are renamed to {package_name}.AppImage in the install dir.

mod install;
mod types;

pub use install::{install, parse_url_target};
pub use types::UrlFormat;

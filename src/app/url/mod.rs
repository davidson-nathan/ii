//! URL-based package installation module
//!
//! This module handles installing packages from direct URLs without automatic updates.
//! Designed for installing specific/older versions in custom slots.

mod install;
mod types;

pub use install::{install, parse_url_target};
pub use types::UrlFormat;

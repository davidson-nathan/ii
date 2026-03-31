//! Safe Rust wrapper for libdpkg (Debian Package Manager Library)
//!
//! This module provides safe, idiomatic Rust bindings for libdpkg,
//! the library that powers dpkg and apt on Debian-based systems.
//!
//! # Example
//!
//! ```no_run
//! use ii::backends::libs::dpkg::{Handle, Package};
//!
//! let handle = Handle::new()?;
//! let db = handle.open_database()?;
//! let pkg = db.find_package("bash")?;
//!
//! println!("{} {}", pkg.name(), pkg.version());
//! # Ok::<(), ii::Error>(())
//! ```

#[cfg(feature = "dpkg")]
mod database;
#[cfg(feature = "dpkg")]
mod error;
#[cfg(feature = "dpkg")]
mod handle;
#[cfg(feature = "dpkg")]
mod package;
#[cfg(feature = "dpkg")]
pub mod sys;
#[cfg(feature = "dpkg")]
mod utils;

#[cfg(feature = "dpkg")]
pub use database::{Database, PackageIter};
#[cfg(feature = "dpkg")]
pub use error::{Error, Result};
#[cfg(feature = "dpkg")]
pub use handle::Handle;
#[cfg(feature = "dpkg")]
pub use package::{Package, PackagePriority, PackageStatus};
#[cfg(feature = "dpkg")]
pub use utils::VersionRelation;

#[cfg(test)]
#[cfg(feature = "dpkg")]
mod tests {
    use super::*;

    #[test]
    fn test_module_exports() {
        // Verify re-exports are available when feature is enabled
        let _error = Error::message;
        let _handle = Handle::new;
        let _package = Package::name;
        let _status = PackageStatus::Installed;
        let _priority = PackagePriority::Required;
        let _version = VersionRelation::EQ;
    }
}

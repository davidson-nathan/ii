//! Safe Rust wrapper for librpm (RPM Package Manager Library)
//!
//! This module provides safe, idiomatic Rust bindings for librpm,
//! the library that powers dnf, yum, and zypper.
//!
//! # Example
//!
//! ```no_run
//! use ii::backends::libs::rpm::{Database, TransactionSet};
//!
//! let ts = TransactionSet::new()?;
//! let db = ts.database()?;
//! let pkg = db.find_package("kernel")?;
//!
//! if let Some(pkg) = pkg {
//!     println!("{} {}", pkg.name(), pkg.version());
//! }
//! # Ok::<(), ii::core::errors::IiError>(())
//! ```

#[cfg(feature = "rpm")]
mod database;
#[cfg(feature = "rpm")]
mod error;
#[cfg(feature = "rpm")]
mod header;
#[cfg(feature = "rpm")]
mod package;
#[cfg(feature = "rpm")]
pub mod sys;
#[cfg(feature = "rpm")]
mod transaction;
#[cfg(feature = "rpm")]
mod utils;

#[cfg(feature = "rpm")]
pub use database::{Database, PackageIterator};
#[cfg(feature = "rpm")]
pub use error::{Error, Result};
#[cfg(feature = "rpm")]
pub use header::Header;
#[cfg(feature = "rpm")]
pub use package::Package;
#[cfg(feature = "rpm")]
pub use transaction::{TransactionFlags, TransactionSet};
#[cfg(feature = "rpm")]
pub use utils::{
    get_rpm_version, set_debug, set_error, set_info, set_verbosity, set_warning, vercmp, vereq,
    verge, vergt, verle, verlt,
};

#[cfg(test)]
#[cfg(feature = "rpm")]
mod tests {
    use super::*;

    #[test]
    fn test_module_exports() {
        // Verify re-exports are available when feature is enabled.
        let _ts = TransactionSet::new;
        let _db = TransactionSet::database;
        let _package = Package::name;
        let _error = Error::TransactionFailed;
        let _header: fn(&Header) = |_| {};
        let _verlt = verlt;
        let _set_debug = set_debug;
    }
}

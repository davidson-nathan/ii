//! Safe Rust wrapper for libalpm (Arch Linux Package Manager Library)
//!
//! This module provides safe, idiomatic Rust bindings for libalpm,
//! the library that powers pacman on Arch Linux and its derivatives.
//!
//! # Example
//!
//! ```no_run
//! use ii::backends::libs::alpm::{Handle, SigLevel};
//!
//! let handle = Handle::new("/", "/var/lib/pacman")?;
//! let db = handle.register_syncdb("core", SigLevel::DEFAULT)?;
//! let pkg = db.get_pkg("linux")?;
//!
//! println!("{} {}", pkg.name(), pkg.version());
//! # Ok::<(), ii::Error>(())
//! ```

#[cfg(feature = "alpm")]
mod db;
#[cfg(feature = "alpm")]
mod error;
#[cfg(feature = "alpm")]
mod handle;
#[cfg(feature = "alpm")]
mod package;
#[cfg(feature = "alpm")]
pub mod sys;
#[cfg(feature = "alpm")]
mod transaction;
#[cfg(feature = "alpm")]
mod utils;

#[cfg(feature = "alpm")]
pub use db::{Db, DbList, PackageIter};
#[cfg(feature = "alpm")]
pub use error::{Error, Result};
#[cfg(feature = "alpm")]
pub use handle::Handle;
#[cfg(feature = "alpm")]
pub use package::Package;
#[cfg(feature = "alpm")]
pub use transaction::{Transaction, TransactionFlags, TransactionState};
#[cfg(feature = "alpm")]
pub use utils::SigLevel;

#[cfg(test)]
#[cfg(feature = "alpm")]
mod tests {
    use super::*;

    #[test]
    fn test_module_exports() {
        // Verify re-exports are available when feature is enabled
        let _db = Db::name;
        let _error = Error::message;
        let _handle = Handle::new;
        let _package = Package::name;
        let _transaction = Transaction::new;
        let _sig_level = SigLevel::DEFAULT;
    }
}

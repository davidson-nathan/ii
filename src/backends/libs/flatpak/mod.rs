//! Safe Rust wrapper for libflatpak (Flatpak Library)
//!
//! This module provides safe, idiomatic Rust bindings for libflatpak,
//! the library for managing Flatpak applications and runtimes.
//!
//! # Example
//!
//! ```no_run
//! use ii::backends::libs::flatpak::{Installation, RefKind};
//!
//! let installation = Installation::new_system()?;
//! let apps = installation.list_installed_refs()?;
//!
//! for app in apps {
//!     println!("{} {}", app.name(), app.arch());
//! }
//! # Ok::<(), ii::core::errors::IiError>(())
//! ```

#[cfg(feature = "flatpak")]
mod error;
#[cfg(feature = "flatpak")]
mod glib;
#[cfg(feature = "flatpak")]
mod installation;
#[cfg(feature = "flatpak")]
mod ref_;
#[cfg(feature = "flatpak")]
mod remote;
#[cfg(feature = "flatpak")]
mod sys;
#[cfg(feature = "flatpak")]
mod transaction;
#[cfg(feature = "flatpak")]
mod utils;

#[cfg(feature = "flatpak")]
pub use error::{Error, Result};
#[cfg(feature = "flatpak")]
pub use installation::{Installation, InstallationKind};
#[cfg(feature = "flatpak")]
pub use ref_::{InstalledRef, Ref, RefKind, RemoteRef};
#[cfg(feature = "flatpak")]
pub use remote::Remote;
#[cfg(feature = "flatpak")]
pub use transaction::{Transaction, TransactionOperation, TransactionResult};
#[cfg(feature = "flatpak")]
pub use utils::{format_ref, get_default_arch, is_valid_ref, parse_ref};

#[cfg(test)]
#[cfg(feature = "flatpak")]
mod tests {
    use super::*;

    #[test]
    fn test_module_exports() {
        // Verify re-exports are available when feature is enabled
        let _installation = Installation::new_system;
        let _ref_kind = RefKind::App;
        let _remote = Remote::name;
        let _transaction = Transaction::new;
        let _error = Error::InstallationFailed;
    }
}

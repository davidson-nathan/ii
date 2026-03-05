//! Safe wrapper for alpm_handle_t

use std::ffi::CString;
use std::marker::PhantomData;
use std::path::Path;
use std::ptr::NonNull;

use super::db::{Db, DbList};
use super::error::{Error, Result};
use super::package::Package;
use super::sys;
use super::transaction::{Transaction, TransactionFlags};
use super::utils::SigLevel;

/// Main ALPM handle
///
/// This is the primary entry point for ALPM operations.
/// It manages the connection to the package database.
///
/// # Thread Safety
///
/// The handle is NOT thread-safe. Do not share across threads.
/// Create separate handles for concurrent operations.
pub struct Handle {
    ptr: NonNull<sys::alpm_handle_t>,
    // Handle is not Send/Sync - ALPM is not thread-safe
    _marker: PhantomData<*mut ()>,
}

impl Handle {
    /// Create a new ALPM handle
    ///
    /// # Arguments
    ///
    /// * `root` - Root directory (usually "/")
    /// * `dbpath` - Database path (usually "/var/lib/pacman")
    ///
    /// # Errors
    ///
    /// Returns an error if initialization fails.
    pub fn new(root: &Path, dbpath: &Path) -> Result<Self> {
        let root_c =
            CString::new(root.to_string_lossy().into_owned()).map_err(|_| Error::WrongArgs)?;
        let dbpath_c =
            CString::new(dbpath.to_string_lossy().into_owned()).map_err(|_| Error::WrongArgs)?;

        let mut err: sys::alpm_errno_t = sys::alpm_errno_t::ALPM_ERR_OK;

        // SAFETY: We pass valid C strings and a valid error pointer
        let ptr = unsafe { sys::alpm_initialize(root_c.as_ptr(), dbpath_c.as_ptr(), &mut err) };

        if ptr.is_null() {
            return Err(Error::from(err));
        }

        // SAFETY: We just checked that ptr is not null
        Ok(Self {
            ptr: unsafe { NonNull::new_unchecked(ptr) },
            _marker: PhantomData,
        })
    }

    /// Get the last error
    pub fn last_error(&self) -> Error {
        // SAFETY: self.ptr is valid and non-null
        let err = unsafe { sys::alpm_errno(self.ptr.as_ptr()) };
        Error::from(err)
    }

    /// Get the local database (installed packages)
    pub fn local_db(&self) -> Db<'_> {
        // SAFETY: self.ptr is valid and non-null
        let db = unsafe { sys::alpm_get_localdb(self.ptr.as_ptr()) };
        Db {
            ptr: unsafe { NonNull::new_unchecked(db) },
            _handle: PhantomData,
        }
    }

    /// Register a sync database
    ///
    /// # Arguments
    ///
    /// * `name` - Database name (e.g., "core", "extra", "community")
    /// * `sig_level` - Signature verification level
    pub fn register_syncdb(&self, name: &str, sig_level: SigLevel) -> Result<Db<'_>> {
        let name_c = CString::new(name).map_err(|_| Error::WrongArgs)?;

        // SAFETY: self.ptr is valid, name_c is a valid C string
        let db = unsafe {
            sys::alpm_register_syncdb(self.ptr.as_ptr(), name_c.as_ptr(), sig_level.bits())
        };

        if db.is_null() {
            return Err(self.last_error());
        }

        Ok(Db {
            ptr: unsafe { NonNull::new_unchecked(db) },
            _handle: PhantomData,
        })
    }

    /// Get all sync databases
    pub fn sync_dbs(&self) -> DbList<'_> {
        // SAFETY: self.ptr is valid
        let list = unsafe { sys::alpm_get_syncdbs(self.ptr.as_ptr()) };
        DbList {
            ptr: list,
            _handle: PhantomData,
        }
    }

    /// Initialize a transaction
    ///
    /// # Arguments
    ///
    /// * `flags` - Transaction flags
    pub fn trans_init(&self, flags: TransactionFlags) -> Result<()> {
        // SAFETY: self.ptr is valid
        let ret = unsafe { sys::alpm_trans_init(self.ptr.as_ptr(), flags.bits()) };

        if ret != 0 {
            return Err(self.last_error());
        }

        Ok(())
    }

    /// Prepare the transaction
    pub fn trans_prepare(&self) -> Result<()> {
        let mut data: *mut sys::alpm_list_t = std::ptr::null_mut();

        // SAFETY: self.ptr is valid, data is a valid pointer
        let ret = unsafe { sys::alpm_trans_prepare(self.ptr.as_ptr(), &mut data) };

        if ret != 0 {
            return Err(self.last_error());
        }

        Ok(())
    }

    /// Commit the transaction
    pub fn trans_commit(&self) -> Result<()> {
        let mut data: *mut sys::alpm_list_t = std::ptr::null_mut();

        // SAFETY: self.ptr is valid
        let ret = unsafe { sys::alpm_trans_commit(self.ptr.as_ptr(), &mut data) };

        if ret != 0 {
            return Err(self.last_error());
        }

        Ok(())
    }

    /// Release the transaction
    pub fn trans_release(&self) -> Result<()> {
        // SAFETY: self.ptr is valid
        let ret = unsafe { sys::alpm_trans_release(self.ptr.as_ptr()) };

        if ret != 0 {
            return Err(self.last_error());
        }

        Ok(())
    }

    /// Add a package to the transaction
    pub fn add_pkg(&self, pkg: &Package) -> Result<()> {
        // SAFETY: self.ptr and pkg.ptr are valid
        let ret = unsafe { sys::alpm_add_pkg(self.ptr.as_ptr(), pkg.ptr.as_ptr()) };

        if ret != 0 {
            return Err(self.last_error());
        }

        Ok(())
    }

    /// Remove a package from the transaction
    pub fn remove_pkg(&self, pkg: &Package) -> Result<()> {
        // SAFETY: self.ptr and pkg.ptr are valid
        let ret = unsafe { sys::alpm_remove_pkg(self.ptr.as_ptr(), pkg.ptr.as_ptr()) };

        if ret != 0 {
            return Err(self.last_error());
        }

        Ok(())
    }

    /// Compare two version strings
    ///
    /// Returns:
    /// - `< 0` if `a < b`
    /// - `0` if `a == b`
    /// - `> 0` if `a > b`
    pub fn vercmp(a: &str, b: &str) -> i32 {
        let a_c = CString::new(a).unwrap_or_default();
        let b_c = CString::new(b).unwrap_or_default();

        // SAFETY: alpm_pkg_vercmp is safe to call with valid C strings
        unsafe { sys::alpm_pkg_vercmp(a_c.as_ptr(), b_c.as_ptr()) }
    }

    /// Get the raw pointer (for advanced use)
    ///
    /// # Safety
    ///
    /// The pointer is valid only while the Handle is alive.
    pub unsafe fn as_ptr(&self) -> *mut sys::alpm_handle_t {
        self.ptr.as_ptr()
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: self.ptr is valid and will be invalid after this
        unsafe {
            sys::alpm_release(self.ptr.as_ptr());
        }
    }
}

// Handle is NOT Send or Sync - ALPM is not thread-safe

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backends::native::detect::Distro;

    /// Check if we're on an Arch-based system with libalpm
    fn is_arch_system() -> bool {
        // Use the existing Distro detection
        match Distro::detect() {
            Ok(distro) => matches!(distro, Distro::Arch | Distro::Manjaro | Distro::EndeavourOS),
            Err(_) => false,
        }
    }

    /// Test handle creation - runs only on Arch-based systems
    #[test]
    fn test_handle_creation() {
        if !is_arch_system() {
            println!("Skipping test - not on Arch-based system");
            return;
        }

        let handle = Handle::new(
            std::path::Path::new("/"),
            std::path::Path::new("/var/lib/pacman"),
        );
        assert!(handle.is_ok(), "Failed to create ALPM handle");
    }

    /// Test local database access - runs only on Arch-based systems
    #[test]
    fn test_local_db() {
        if !is_arch_system() {
            println!("Skipping test - not on Arch-based system");
            return;
        }

        let handle = Handle::new(
            std::path::Path::new("/"),
            std::path::Path::new("/var/lib/pacman"),
        )
        .unwrap();
        let local_db = handle.local_db();

        // Just verify we can get the database name
        let _name = local_db.name();
    }

    /// Test package query - runs only on Arch-based systems
    #[test]
    fn test_get_package() {
        if !is_arch_system() {
            println!("Skipping test - not on Arch-based system");
            return;
        }

        let handle = Handle::new(
            std::path::Path::new("/"),
            std::path::Path::new("/var/lib/pacman"),
        )
        .unwrap();
        let local_db = handle.local_db();

        // Try to get a common package (pacman itself)
        let result = local_db.get_pkg("pacman");
        if let Ok(pkg) = result {
            println!("Found package: {} {}", pkg.name(), pkg.version());
        }
    }

    /// Test register sync database - runs only on Arch-based systems
    #[test]
    fn test_register_syncdb() {
        if !is_arch_system() {
            println!("Skipping test - not on Arch-based system");
            return;
        }

        let handle = Handle::new(
            std::path::Path::new("/"),
            std::path::Path::new("/var/lib/pacman"),
        )
        .unwrap();

        // Try to register core database
        let result = handle.register_syncdb("core", SigLevel::DEFAULT);
        if let Ok(db) = result {
            println!("Registered sync database: {}", db.name());
        }
    }

    /// Test version comparison - works on any system (doesn't need libalpm)
    #[test]
    fn test_version_compare() {
        // Test version comparison
        let cmp = Handle::vercmp("1.0.0", "2.0.0");
        assert!(cmp < 0, "1.0.0 should be less than 2.0.0");

        let cmp = Handle::vercmp("2.0.0", "1.0.0");
        assert!(cmp > 0, "2.0.0 should be greater than 1.0.0");

        let cmp = Handle::vercmp("1.0.0", "1.0.0");
        assert_eq!(cmp, 0, "1.0.0 should equal 1.0.0");
    }
}

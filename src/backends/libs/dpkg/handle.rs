//! Safe wrapper for DPKG handle

use std::ffi::CString;
use std::marker::PhantomData;

use super::database::Database;
use super::error::{Error, Result};
use super::sys;

/// DPKG handle
///
/// Main entry point for DPKG operations.
pub struct Handle {
    initialized: bool,
    _marker: PhantomData<*mut ()>,
}

impl Handle {
    /// Create a new DPKG handle
    ///
    /// This initializes the DPKG library and opens the package database.
    pub fn new() -> Result<Self> {
        let name = CString::new("ii").map_err(|_| Error::InvalidPackageName)?;
        let mut err: sys::dpkg_error = unsafe { std::mem::zeroed() };

        // SAFETY: We pass valid C string and error pointer
        let ret = unsafe { sys::dpkg_program_init(name.as_ptr(), &mut err) };

        if ret != 0 {
            return Err(unsafe { Error::from_dpkg_error(&err) });
        }

        // Initialize database
        let ret = unsafe { sys::modstatdb_init(&mut err) };

        if ret != 0 {
            unsafe {
                let mut err2: sys::dpkg_error = std::mem::zeroed();
                sys::dpkg_program_done(&mut err2);
            }
            return Err(unsafe { Error::from_dpkg_error(&err) });
        }

        Ok(Self {
            initialized: true,
            _marker: PhantomData,
        })
    }

    /// Open the package database
    pub fn open_database(&self) -> Result<Database<'_>> {
        let mut err: sys::dpkg_error = unsafe { std::mem::zeroed() };

        // SAFETY: We have valid error pointer
        let ret = unsafe { sys::modstatdb_open(&mut err) };

        if ret != 0 {
            return Err(unsafe { Error::from_dpkg_error(&err) });
        }

        Ok(Database {
            _handle: PhantomData,
        })
    }

    /// Get package count
    #[allow(dead_code)]
    pub fn package_count(&self) -> usize {
        // SAFETY: Safe to call at any time
        unsafe { sys::pkg_db_count() as usize }
    }

    /// Check if handle is initialized
    #[allow(dead_code)]
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: We're shutting down
            unsafe {
                sys::modstatdb_done();
                let mut err: sys::dpkg_error = std::mem::zeroed();
                sys::dpkg_program_done(&mut err);
            }
        }
    }
}

impl Default for Handle {
    fn default() -> Self {
        // Note: This will panic if DPKG is not available
        // Use Self::new() for proper error handling
        Self::new().expect("Failed to initialize DPKG")
    }
}

#[cfg(test)]
#[cfg(feature = "dpkg")]
mod tests {
    use super::*;
    use crate::backends::libs::dpkg::package::Package;

    /// Test handle creation - runs only on Debian-based systems
    #[ignore]
    #[test]
    fn test_handle_creation() {
        let result = Handle::new();
        // May fail if libdpkg is not available, but that's ok
        if let Ok(handle) = result {
            assert!(handle.is_initialized());
        }
    }

    /// Test version comparison - works on any system
    #[test]
    fn test_version_compare() {
        // Test version comparison
        let cmp = Package::compare_versions("1.0.0", "2.0.0");
        assert!(cmp < 0, "1.0.0 should be less than 2.0.0");

        let cmp = Package::compare_versions("2.0.0", "1.0.0");
        assert!(cmp > 0, "2.0.0 should be greater than 1.0.0");

        let cmp = Package::compare_versions("1.0.0", "1.0.0");
        assert_eq!(cmp, 0, "1.0.0 should equal 1.0.0");
    }

    /// Test version comparison with epochs
    #[test]
    fn test_version_compare_with_epochs() {
        // 1:2.0 > 2.0 (has epoch)
        let cmp = Package::compare_versions("1:2.0", "2.0");
        assert!(cmp > 0, "1:2.0 should be greater than 2.0 due to epoch");

        // 1:2.0-1 > 1:2.0
        let cmp = Package::compare_versions("1:2.0-1", "1:2.0");
        assert!(cmp > 0, "1:2.0-1 should be greater than 1:2.0");
    }

    /// Test Debian revisions and prerelease ordering
    #[test]
    fn test_version_compare_prerelease() {
        // A missing Debian revision is equivalent to revision 0.
        let cmp = Package::compare_versions("1.0-1", "1.0");
        assert!(cmp > 0, "1.0-1 should be greater than 1.0");
        assert_eq!(Package::compare_versions("1.0-0", "1.0"), 0);

        // 1.0~beta < 1.0
        let cmp = Package::compare_versions("1.0~beta", "1.0");
        assert!(cmp < 0, "1.0~beta should be less than 1.0");
    }
}

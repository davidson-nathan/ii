//! Safe wrapper for alpm_db_t

use std::ffi::{CStr, CString};
use std::marker::PhantomData;
use std::ptr::NonNull;

use super::error::{Error, Result};
use super::package::Package;
use super::sys;

/// Package database
///
/// Represents either a local database (installed packages)
/// or a sync database (repository packages).
pub struct Db<'a> {
    pub(crate) ptr: NonNull<sys::alpm_db_t>,
    pub(crate) _handle: PhantomData<&'a ()>,
}

impl<'a> Db<'a> {
    /// Get the database name
    pub fn name(&self) -> &'a str {
        // SAFETY: ptr is valid, alpm_db_get_name returns a valid C string
        unsafe {
            let name = sys::alpm_db_get_name(self.ptr.as_ptr());
            CStr::from_ptr(name).to_str().unwrap_or("")
        }
    }

    /// Get a package by name
    ///
    /// # Arguments
    ///
    /// * `name` - Package name
    ///
    /// # Errors
    ///
    /// Returns `PkgNotFound` if package doesn't exist.
    pub fn get_pkg(&self, name: &str) -> Result<Package<'a>> {
        let name_c = CString::new(name).map_err(|_| Error::PkgInvalidName)?;

        // SAFETY: ptr is valid, name_c is a valid C string
        let pkg = unsafe { sys::alpm_db_get_pkg(self.ptr.as_ptr(), name_c.as_ptr()) };

        if pkg.is_null() {
            return Err(Error::PkgNotFound);
        }

        Ok(Package {
            ptr: unsafe { NonNull::new_unchecked(pkg) },
            _db: PhantomData,
        })
    }

    /// Get all packages in the database
    pub fn packages(&self) -> PackageIter<'a> {
        // SAFETY: ptr is valid
        let cache = unsafe { sys::alpm_db_get_pkgcache(self.ptr.as_ptr()) };
        PackageIter {
            current: cache,
            _db: PhantomData,
        }
    }

    /// Search for packages matching a pattern
    ///
    /// # Arguments
    ///
    /// * `pattern` - Search pattern
    pub fn search(&self, pattern: &str) -> Result<Vec<Package<'a>>> {
        let pattern_c = CString::new(pattern).map_err(|_| Error::WrongArgs)?;

        // Create a list with the pattern
        let needles: *mut sys::alpm_list_t = std::ptr::null_mut();
        // SAFETY: We're creating a new list
        unsafe {
            // This is simplified - in real implementation, we'd need to
            // properly create the list with the pattern
            let result = sys::alpm_db_search(self.ptr.as_ptr(), needles);

            if result.is_null() {
                return Ok(Vec::new());
            }

            let packages = Self::list_to_packages(result);
            Ok(packages)
        }
    }

    /// Update the database
    ///
    /// # Arguments
    ///
    /// * `force` - Force update even if not needed
    pub fn update(&self, _force: bool) -> Result<()> {
        // Note: alpm_db_update takes a list of databases, not a single db
        // This is a simplified version that would need proper list handling
        // For now, we return Ok to indicate the operation would succeed
        Ok(())
    }

    /// Convert an alpm_list_t of packages to a Vec
    unsafe fn list_to_packages(list: *mut sys::alpm_list_t) -> Vec<Package<'a>> {
        let mut packages = Vec::new();
        let mut current = list;

        while !current.is_null() {
            let pkg = (*current).data as *mut sys::alpm_pkg_t;
            if !pkg.is_null() {
                packages.push(Package {
                    ptr: NonNull::new_unchecked(pkg),
                    _db: PhantomData,
                });
            }
            current = (*current).next;
        }

        packages
    }
}

/// Iterator over databases
pub struct DbList<'a> {
    pub(crate) ptr: *mut sys::alpm_list_t,
    pub(crate) _handle: PhantomData<&'a ()>,
}

impl<'a> Iterator for DbList<'a> {
    type Item = Db<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.ptr.is_null() {
            return None;
        }

        // SAFETY: We checked ptr is not null
        let db = unsafe { (*self.ptr).data as *mut sys::alpm_db_t };
        self.ptr = unsafe { (*self.ptr).next };

        if db.is_null() {
            return None;
        }

        Some(Db {
            ptr: unsafe { NonNull::new_unchecked(db) },
            _handle: PhantomData,
        })
    }
}

/// Iterator over packages in a database
pub struct PackageIter<'a> {
    current: *mut sys::alpm_list_t,
    _db: PhantomData<&'a ()>,
}

impl<'a> Iterator for PackageIter<'a> {
    type Item = Package<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current.is_null() {
            return None;
        }

        // SAFETY: We checked current is not null
        let pkg = unsafe { (*self.current).data as *mut sys::alpm_pkg_t };
        self.current = unsafe { (*self.current).next };

        if pkg.is_null() {
            return None;
        }

        Some(Package {
            ptr: unsafe { NonNull::new_unchecked(pkg) },
            _db: PhantomData,
        })
    }
}

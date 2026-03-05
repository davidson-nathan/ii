//! Safe wrapper for DPKG database

use std::ffi::{CStr, CString};
use std::marker::PhantomData;
use std::ptr::NonNull;

use super::error::{Error, Result};
use super::package::Package;
use super::sys;

/// DPKG package database
pub struct Database<'a> {
    pub(crate) _handle: PhantomData<&'a ()>,
}

impl<'a> Database<'a> {
    /// Find a package by name
    pub fn find_package(&self, name: &str) -> Result<Package<'a>> {
        let name_c = CString::new(name).map_err(|_| Error::InvalidPackageName)?;

        // SAFETY: name_c is valid C string
        let pkg = unsafe { sys::pkg_db_find(name_c.as_ptr()) };

        if pkg.is_null() {
            return Err(Error::PackageNotFound(name.to_string()));
        }

        Ok(Package {
            ptr: unsafe { NonNull::new_unchecked(pkg) },
            _db: PhantomData,
        })
    }

    /// Find a package by name and architecture
    #[allow(dead_code)]
    pub fn find_package_arch(&self, name: &str, arch: &str) -> Result<Package<'a>> {
        let name_c = CString::new(name).map_err(|_| Error::InvalidPackageName)?;
        let arch_c = CString::new(arch).map_err(|_| Error::InvalidPackageName)?;

        // SAFETY: Both C strings are valid
        let pkg = unsafe { sys::pkg_db_find_pkg(name_c.as_ptr(), arch_c.as_ptr()) };

        if pkg.is_null() {
            return Err(Error::PackageNotFound(format!("{}:{}", name, arch)));
        }

        Ok(Package {
            ptr: unsafe { NonNull::new_unchecked(pkg) },
            _db: PhantomData,
        })
    }

    /// Iterate over all packages
    #[allow(dead_code)]
    pub fn packages(&self) -> PackageIter<'a> {
        // SAFETY: Safe to create iterator
        let iter = unsafe { sys::pkg_db_iter_new() };
        PackageIter {
            ptr: iter,
            _db: PhantomData,
        }
    }
}

/// Iterator over packages in the database
pub struct PackageIter<'a> {
    ptr: *mut std::ffi::c_void,
    _db: PhantomData<&'a ()>,
}

impl<'a> Iterator for PackageIter<'a> {
    type Item = Package<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.ptr.is_null() {
            return None;
        }

        // SAFETY: We checked ptr is not null
        let pkg = unsafe { sys::pkg_db_iter_next(self.ptr) };

        if pkg.is_null() {
            // Free the iterator
            unsafe { sys::pkg_db_iter_free(self.ptr) };
            self.ptr = std::ptr::null_mut();
            return None;
        }

        Some(Package {
            ptr: unsafe { NonNull::new_unchecked(pkg) },
            _db: PhantomData,
        })
    }
}

impl<'a> Drop for PackageIter<'a> {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: ptr is valid
            unsafe { sys::pkg_db_iter_free(self.ptr) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Note: These tests verify the struct layout and basic functionality
    // that doesn't require actual libdpkg

    // PackageIter contains raw pointers and is not Send/Sync
    // This is expected behavior for FFI types
}

//! Safe wrapper for RPM database access.

use std::ffi::{c_void, CString};
use std::marker::PhantomData;

use super::sys::*;
use super::{Error, Package, Result};

fn cstring_name(name: &str) -> Result<CString> {
    CString::new(name).map_err(|_| Error::invalid_cstring("package name"))
}

/// Safe wrapper for an opened RPM database.
pub struct Database<'ts> {
    db: rpmdb,
    _marker: PhantomData<&'ts rpmts_s>,
}

impl<'ts> Database<'ts> {
    /// Create a new database wrapper.
    pub(crate) fn new(ts: rpmts) -> Result<Self> {
        // SAFETY: `ts` is a valid transaction pointer obtained from librpm.
        let db = unsafe { rpmtsGetRdb(ts) };
        if db.is_null() {
            return Err(Error::DatabaseFailed("database is not opened".to_string()));
        }

        Ok(Database {
            db,
            _marker: PhantomData,
        })
    }

    /// Find the first package that matches a name.
    pub fn find_package(&self, name: &str) -> Result<Option<Package>> {
        let name_cstr = cstring_name(name)?;

        // SAFETY: `self.db` is valid and `name_cstr` is NUL-terminated.
        let count = unsafe { rpmdbCountPackages(self.db, name_cstr.as_ptr()) };
        if count < 0 {
            return Err(Error::DatabaseFailed(format!(
                "failed to count packages for {}",
                name
            )));
        }
        if count == 0 {
            return Ok(None);
        }

        // SAFETY: inputs are valid; key points to a stable C string for this call.
        let iter = unsafe {
            rpmdbGetIterator(
                self.db,
                RPMTAG_NAME,
                name_cstr.as_ptr() as *const c_void,
                name.as_bytes().len(),
            )
        };

        if iter.is_null() {
            return Err(Error::DatabaseFailed(format!(
                "failed to create iterator for {}",
                name
            )));
        }

        // SAFETY: `iter` is valid until freed.
        let package = unsafe {
            let header = rpmdbNextIterator(iter);
            let pkg = if header.is_null() {
                None
            } else {
                // Link the header so package ownership is independent from iterator lifetime.
                let linked_header = headerLink(header);
                Some(Package::from_header(linked_header))
            };
            rpmdbFreeIterator(iter);
            pkg
        };

        Ok(package)
    }

    /// Find all packages that match a name.
    pub fn find_packages(&self, name: &str) -> Result<Vec<Package>> {
        let name_cstr = cstring_name(name)?;

        // SAFETY: `self.db` is valid and `name_cstr` is NUL-terminated.
        let count = unsafe { rpmdbCountPackages(self.db, name_cstr.as_ptr()) };
        if count < 0 {
            return Err(Error::DatabaseFailed(format!(
                "failed to count packages for {}",
                name
            )));
        }
        if count == 0 {
            return Ok(Vec::new());
        }

        // SAFETY: inputs are valid; key points to a stable C string for this call.
        let iter = unsafe {
            rpmdbGetIterator(
                self.db,
                RPMTAG_NAME,
                name_cstr.as_ptr() as *const c_void,
                name.as_bytes().len(),
            )
        };

        if iter.is_null() {
            return Err(Error::DatabaseFailed(format!(
                "failed to create iterator for {}",
                name
            )));
        }

        let mut packages = Vec::new();

        // SAFETY: `iter` is valid until freed.
        unsafe {
            loop {
                let header = rpmdbNextIterator(iter);
                if header.is_null() {
                    break;
                }
                let linked_header = headerLink(header);
                packages.push(Package::from_header(linked_header));
            }
            rpmdbFreeIterator(iter);
        }

        Ok(packages)
    }

    /// Count packages matching the given name.
    pub fn count_packages(&self, name: &str) -> Result<i32> {
        let name_cstr = cstring_name(name)?;

        // SAFETY: `self.db` is valid and `name_cstr` is NUL-terminated.
        let count = unsafe { rpmdbCountPackages(self.db, name_cstr.as_ptr()) };
        if count < 0 {
            return Err(Error::DatabaseFailed(format!(
                "failed to count packages for {}",
                name
            )));
        }

        Ok(count)
    }

    /// Iterate over all packages in the database.
    pub fn packages(&self) -> PackageIterator<'_> {
        PackageIterator {
            iter: std::ptr::null_mut(),
            db: self.db,
            exhausted: false,
            _marker: PhantomData,
        }
    }
}

/// Iterator over installed packages.
pub struct PackageIterator<'db> {
    iter: rpmdbMatchIterator,
    db: rpmdb,
    exhausted: bool,
    _marker: PhantomData<&'db rpmdb_s>,
}

impl Iterator for PackageIterator<'_> {
    type Item = Package;

    fn next(&mut self) -> Option<Self::Item> {
        if self.exhausted {
            return None;
        }

        // SAFETY: `self.db` and iterator pointer are owned by this iterator instance.
        unsafe {
            if self.iter.is_null() {
                // `rpmtag=0` iterates all installed packages.
                self.iter = rpmdbGetIterator(self.db, 0, std::ptr::null(), 0);
                if self.iter.is_null() {
                    self.exhausted = true;
                    return None;
                }
            }

            let header = rpmdbNextIterator(self.iter);
            if header.is_null() {
                self.exhausted = true;
                rpmdbFreeIterator(self.iter);
                self.iter = std::ptr::null_mut();
                return None;
            }

            let linked_header = headerLink(header);
            Some(Package::from_header(linked_header))
        }
    }
}

impl Drop for PackageIterator<'_> {
    fn drop(&mut self) {
        if self.iter.is_null() {
            return;
        }

        // SAFETY: iterator was created by librpm and has not yet been freed.
        unsafe {
            rpmdbFreeIterator(self.iter);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_invalid_package_name_rejected() {
        let db = Database {
            db: std::ptr::null_mut(),
            _marker: PhantomData,
        };

        let result = db.count_packages("bad\0name");
        assert!(matches!(result, Err(Error::InvalidPackage(_))));
    }
}

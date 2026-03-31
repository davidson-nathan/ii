//! Safe wrapper for alpm_pkg_t

use std::ffi::CStr;
use std::marker::PhantomData;
use std::ptr::NonNull;
use std::time::Duration;

use super::sys;

/// Package information
///
/// Represents a package from any database.
pub struct Package<'a> {
    pub(crate) ptr: NonNull<sys::alpm_pkg_t>,
    pub(crate) _db: PhantomData<&'a ()>,
}

impl<'a> Package<'a> {
    /// Get package name
    pub fn name(&self) -> &'a str {
        // SAFETY: ptr is valid, returns valid C string
        unsafe {
            let name = sys::alpm_pkg_get_name(self.ptr.as_ptr());
            CStr::from_ptr(name).to_str().unwrap_or("")
        }
    }

    /// Get package version
    pub fn version(&self) -> &'a str {
        // SAFETY: ptr is valid
        unsafe {
            let version = sys::alpm_pkg_get_version(self.ptr.as_ptr());
            CStr::from_ptr(version).to_str().unwrap_or("")
        }
    }

    /// Get package description
    pub fn description(&self) -> Option<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let desc = sys::alpm_pkg_get_desc(self.ptr.as_ptr());
            if desc.is_null() {
                None
            } else {
                CStr::from_ptr(desc).to_str().ok()
            }
        }
    }

    /// Get package URL
    pub fn url(&self) -> Option<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let url = sys::alpm_pkg_get_url(self.ptr.as_ptr());
            if url.is_null() {
                None
            } else {
                CStr::from_ptr(url).to_str().ok()
            }
        }
    }

    /// Get package architecture
    pub fn arch(&self) -> Option<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let arch = sys::alpm_pkg_get_arch(self.ptr.as_ptr());
            if arch.is_null() {
                None
            } else {
                CStr::from_ptr(arch).to_str().ok()
            }
        }
    }

    /// Get packager name
    pub fn packager(&self) -> Option<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let packager = sys::alpm_pkg_get_packager(self.ptr.as_ptr());
            if packager.is_null() {
                None
            } else {
                CStr::from_ptr(packager).to_str().ok()
            }
        }
    }

    /// Get package filename
    pub fn filename(&self) -> Option<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let filename = sys::alpm_pkg_get_filename(self.ptr.as_ptr());
            if filename.is_null() {
                None
            } else {
                CStr::from_ptr(filename).to_str().ok()
            }
        }
    }

    /// Get MD5 checksum
    pub fn md5sum(&self) -> Option<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let sum = sys::alpm_pkg_get_md5sum(self.ptr.as_ptr());
            if sum.is_null() {
                None
            } else {
                CStr::from_ptr(sum).to_str().ok()
            }
        }
    }

    /// Get SHA256 checksum
    pub fn sha256sum(&self) -> Option<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let sum = sys::alpm_pkg_get_sha256sum(self.ptr.as_ptr());
            if sum.is_null() {
                None
            } else {
                CStr::from_ptr(sum).to_str().ok()
            }
        }
    }

    /// Get build date
    pub fn build_date(&self) -> Duration {
        // SAFETY: ptr is valid
        unsafe {
            let date = sys::alpm_pkg_get_builddate(self.ptr.as_ptr());
            Duration::from_secs(date as u64)
        }
    }

    /// Get install date (for local packages)
    pub fn install_date(&self) -> Option<Duration> {
        // SAFETY: ptr is valid
        unsafe {
            let date = sys::alpm_pkg_get_installdate(self.ptr.as_ptr());
            if date == 0 {
                None
            } else {
                Some(Duration::from_secs(date as u64))
            }
        }
    }

    /// Get download size
    pub fn size(&self) -> u64 {
        // SAFETY: ptr is valid
        unsafe { sys::alpm_pkg_get_size(self.ptr.as_ptr()) as u64 }
    }

    /// Get installed size
    pub fn installed_size(&self) -> u64 {
        // SAFETY: ptr is valid
        unsafe { sys::alpm_pkg_get_isize(self.ptr.as_ptr()) as u64 }
    }

    /// Check if package is explicitly installed
    pub fn is_explicit(&self) -> bool {
        // SAFETY: ptr is valid
        // ALPM_PKG_REASON_EXPLICIT = 0, ALPM_PKG_REASON_DEPEND = 1
        unsafe { sys::alpm_pkg_get_reason(self.ptr.as_ptr()) == 0 }
    }

    /// Get licenses
    pub fn licenses(&self) -> Vec<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let list = sys::alpm_pkg_get_licenses(self.ptr.as_ptr());
            list_to_strings(list)
        }
    }

    /// Get groups
    pub fn groups(&self) -> Vec<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let list = sys::alpm_pkg_get_groups(self.ptr.as_ptr());
            list_to_strings(list)
        }
    }

    /// Get dependencies
    pub fn depends(&self) -> Vec<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let list = sys::alpm_pkg_get_depends(self.ptr.as_ptr());
            list_to_strings(list)
        }
    }

    /// Get optional dependencies
    pub fn optdepends(&self) -> Vec<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let list = sys::alpm_pkg_get_optdepends(self.ptr.as_ptr());
            list_to_strings(list)
        }
    }

    /// Get conflicts
    pub fn conflicts(&self) -> Vec<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let list = sys::alpm_pkg_get_conflicts(self.ptr.as_ptr());
            list_to_strings(list)
        }
    }

    /// Get provides
    pub fn provides(&self) -> Vec<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let list = sys::alpm_pkg_get_provides(self.ptr.as_ptr());
            list_to_strings(list)
        }
    }

    /// Get replaces
    pub fn replaces(&self) -> Vec<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let list = sys::alpm_pkg_get_replaces(self.ptr.as_ptr());
            list_to_strings(list)
        }
    }

    /// Get database containing this package
    pub fn db(&self) -> Option<super::Db<'a>> {
        // SAFETY: ptr is valid
        unsafe {
            let db = sys::alpm_pkg_get_db(self.ptr.as_ptr());
            if db.is_null() {
                None
            } else {
                Some(super::Db {
                    ptr: NonNull::new_unchecked(db),
                    _handle: PhantomData,
                })
            }
        }
    }
}

// Helper functions

/// Convert alpm_list_t of strings to Vec<&str>
unsafe fn list_to_strings(list: *mut sys::alpm_list_t) -> Vec<&'static str> {
    let mut result = Vec::new();
    let mut current = list;

    while !current.is_null() {
        let data = (*current).data as *const i8;
        if !data.is_null() {
            if let Ok(s) = CStr::from_ptr(data).to_str() {
                result.push(s);
            }
        }
        current = (*current).next;
    }

    result
}

impl<'a> std::fmt::Display for Package<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.name(), self.version())
    }
}

impl<'a> std::fmt::Debug for Package<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Package")
            .field("name", &self.name())
            .field("version", &self.version())
            .field("description", &self.description())
            .field("arch", &self.arch())
            .field("size", &self.size())
            .field("installed_size", &self.installed_size())
            .finish()
    }
}

#[cfg(test)]
#[cfg(feature = "alpm")]
mod tests {
    use super::*;

    // Test Display implementation - verify the trait is implemented
    #[test]
    fn test_package_display_trait_implemented() {
        fn takes_display<T: std::fmt::Display>() {}
        takes_display::<Package<'_>>();
    }

    // Test Debug implementation - verify trait is implemented
    #[test]
    fn test_package_debug_trait_implemented() {
        fn takes_debug<T: std::fmt::Debug>() {}
        takes_debug::<Package<'_>>();
    }

    // Test list_to_strings with null pointer - safe, no FFI
    #[test]
    fn test_list_to_strings_null() {
        let result = unsafe { list_to_strings(std::ptr::null_mut()) };
        assert!(result.is_empty());
    }

    // Test list_to_strings function exists and is callable
    #[test]
    fn test_list_to_strings_function_exists() {
        let _ = list_to_strings;
    }
}

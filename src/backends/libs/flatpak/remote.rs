//! Safe wrapper for FlatpakRemote

use super::glib::{cstr_to_string, opt_cstr_to_string, GObjectPtr};
use super::sys::*;

/// Safe wrapper for FlatpakRemote
pub struct Remote {
    inner: GObjectPtr,
}

impl Remote {
    /// Create from raw pointer
    ///
    /// # Safety
    /// The pointer must be valid
    pub unsafe fn from_raw_ptr(ptr: *mut FlatpakRemote) -> Self {
        Remote {
            inner: GObjectPtr::from_raw(ptr as *mut GObject),
        }
    }

    /// Get the remote name
    pub fn name(&self) -> String {
        unsafe {
            let ptr = flatpak_remote_get_name(self.as_ptr());
            cstr_to_string(ptr)
        }
    }

    /// Get the remote title
    pub fn title(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_remote_get_title(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the remote URL
    pub fn url(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_remote_get_url(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the remote type
    pub fn remote_type(&self) -> i32 {
        unsafe { flatpak_remote_get_type_(self.as_ptr()) }
    }

    /// Check if the remote is disabled
    pub fn is_disabled(&self) -> bool {
        unsafe { flatpak_remote_get_disabled(self.as_ptr()) }
    }

    /// Get the remote filter
    pub fn filter(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_remote_get_filter(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the remote comment
    pub fn comment(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_remote_get_comment(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the remote description
    pub fn description(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_remote_get_description(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the remote homepage
    pub fn homepage(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_remote_get_homepage(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the remote icon
    pub fn icon(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_remote_get_icon(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Check if the remote should be enumerated
    pub fn no_enumerate(&self) -> bool {
        unsafe { flatpak_remote_get_noenumerate(self.as_ptr()) }
    }

    /// Get the remote priority
    pub fn priority(&self) -> i32 {
        unsafe { flatpak_remote_get_priority(self.as_ptr()) }
    }

    /// Get the raw pointer
    fn as_ptr(&self) -> *mut FlatpakRemote {
        self.inner.as_ptr() as *mut FlatpakRemote
    }
}

impl Clone for Remote {
    fn clone(&self) -> Self {
        Remote {
            inner: self.inner.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_remote_type() {
        // Test that the function compiles
        // Actual testing requires a real Flatpak installation
        // This is a compile-time check only
    }

    #[test]
    fn test_disabled_flag() {
        // Test that the function compiles
        // Actual testing requires a real Flatpak installation
        // This is a compile-time check only
    }
}

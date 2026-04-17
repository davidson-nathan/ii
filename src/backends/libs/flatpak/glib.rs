//! GLib helper functions
//!
//! This module provides safe wrappers and utilities for working with GLib types.

use std::ffi::{c_char, CStr};
use std::ptr::NonNull;

use super::sys::*;

/// RAII wrapper for GObject reference counting
pub struct GObjectPtr {
    ptr: NonNull<GObject>,
    owned: bool,
}

impl GObjectPtr {
    /// Create a new GObjectPtr from a raw pointer, taking ownership
    ///
    /// # Safety
    /// The pointer must be valid
    pub unsafe fn from_raw(ptr: *mut GObject) -> Self {
        GObjectPtr {
            ptr: NonNull::new_unchecked(ptr),
            owned: true,
        }
    }

    /// Get the raw pointer
    pub fn as_ptr(&self) -> *mut GObject {
        self.ptr.as_ptr()
    }
}

impl Clone for GObjectPtr {
    fn clone(&self) -> Self {
        unsafe {
            g_object_ref(self.ptr.as_ptr());
        }
        GObjectPtr {
            ptr: self.ptr,
            owned: true,
        }
    }
}

impl Drop for GObjectPtr {
    fn drop(&mut self) {
        if self.owned {
            unsafe {
                g_object_unref(self.ptr.as_ptr());
            }
        }
    }
}

/// Convert a C string to a Rust string, returning None if null
///
/// # Safety
/// The pointer must be valid or null
pub unsafe fn opt_cstr_to_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        None
    } else {
        CStr::from_ptr(ptr).to_str().ok().map(|s| s.to_owned())
    }
}

/// Convert a C string to a Rust string, empty if null
///
/// # Safety
/// The pointer must be valid or null
pub unsafe fn cstr_to_string(ptr: *const c_char) -> String {
    opt_cstr_to_string(ptr).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_opt_cstr_to_string() {
        unsafe {
            assert_eq!(opt_cstr_to_string(std::ptr::null()), None);
            let test_str = b"test\0";
            assert_eq!(
                opt_cstr_to_string(test_str.as_ptr() as *const i8),
                Some("test".to_string())
            );
        }
    }

    #[test]
    fn test_cstr_to_string() {
        unsafe {
            assert_eq!(cstr_to_string(std::ptr::null()), String::new());
            let test_str = b"test\0";
            assert_eq!(
                cstr_to_string(test_str.as_ptr() as *const i8),
                "test".to_string()
            );
        }
    }
}

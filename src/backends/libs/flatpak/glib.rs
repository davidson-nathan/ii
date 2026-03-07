//! GLib helper functions
//!
//! This module provides safe wrappers and utilities for working with GLib types.

use std::ffi::{c_char, c_void, CStr};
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
    /// The pointer must be valid or null
    pub unsafe fn from_raw_opt(ptr: *mut GObject) -> Option<Self> {
        NonNull::new(ptr).map(|ptr| GObjectPtr { ptr, owned: true })
    }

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

    /// Create a new GObjectPtr from a raw pointer, not taking ownership
    ///
    /// # Safety
    /// The pointer must be valid
    pub unsafe fn from_raw_borrowed(ptr: *mut GObject) -> Self {
        GObjectPtr {
            ptr: NonNull::new_unchecked(ptr),
            owned: false,
        }
    }

    /// Get the raw pointer
    pub fn as_ptr(&self) -> *mut GObject {
        self.ptr.as_ptr()
    }

    /// Add a reference to the GObject
    pub fn ref_count(&self) {
        unsafe {
            g_object_ref(self.ptr.as_ptr());
        }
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

/// RAII wrapper for GList
pub struct GListPtr {
    ptr: *mut GList,
    owned: bool,
}

impl GListPtr {
    /// Create a new GListPtr from a raw pointer, taking ownership
    ///
    /// # Safety
    /// The pointer must be valid or null
    pub unsafe fn from_raw_opt(ptr: *mut GList) -> Option<Self> {
        if ptr.is_null() {
            None
        } else {
            Some(GListPtr { ptr, owned: true })
        }
    }

    /// Get the length of the list
    pub fn len(&self) -> u32 {
        unsafe { g_list_length(self.ptr) }
    }

    /// Check if the list is empty
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Get the data at the given index
    ///
    /// # Safety
    /// The index must be valid
    pub unsafe fn get_nth(&self, n: u32) -> *mut c_void {
        g_list_nth_data(self.ptr, n)
    }

    /// Create an iterator over the list
    pub fn iter<T>(&self) -> GListIter<T> {
        GListIter {
            list: self.ptr,
            current: self.ptr,
            _phantom: std::marker::PhantomData,
        }
    }
}

impl Drop for GListPtr {
    fn drop(&mut self) {
        if self.owned && !self.ptr.is_null() {
            unsafe {
                g_list_free(self.ptr);
            }
        }
    }
}

/// Iterator over GList
pub struct GListIter<'a, T> {
    list: *mut GList,
    current: *mut GList,
    _phantom: std::marker::PhantomData<&'a T>,
}

impl<'a, T> Iterator for GListIter<'a, T> {
    type Item = *mut T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current.is_null() {
            None
        } else {
            unsafe {
                let data = (*self.current).data as *mut T;
                self.current = (*self.current).next;
                Some(data)
            }
        }
    }
}

/// RAII wrapper for GError
pub struct GErrorPtr {
    ptr: *mut GError,
}

impl GErrorPtr {
    /// Create a new GErrorPtr from a raw pointer, taking ownership
    ///
    /// # Safety
    /// The pointer must be valid or null
    pub unsafe fn from_raw_opt(ptr: *mut GError) -> Option<Self> {
        if ptr.is_null() {
            None
        } else {
            Some(GErrorPtr { ptr })
        }
    }

    /// Get the error message
    pub fn message(&self) -> Option<&str> {
        unsafe {
            if (*self.ptr).message.is_null() {
                None
            } else {
                CStr::from_ptr((*self.ptr).message).to_str().ok()
            }
        }
    }

    /// Get the error domain
    pub fn domain(&self) -> u32 {
        unsafe { (*self.ptr).domain }
    }

    /// Get the error code
    pub fn code(&self) -> i32 {
        unsafe { (*self.ptr).code }
    }
}

impl Drop for GErrorPtr {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                g_error_free(self.ptr);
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

/// Duplicate a C string using GLib's g_strdup
///
/// # Safety
/// The pointer must be valid or null
pub unsafe fn g_strdup(ptr: *const c_char) -> *mut c_char {
    super::sys::g_strdup(ptr)
}

/// Free memory allocated by GLib
///
/// # Safety
/// The pointer must have been allocated by GLib
pub unsafe fn g_free(mem: *mut c_void) {
    super::sys::g_free(mem);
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

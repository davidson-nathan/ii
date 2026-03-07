//! Safe wrappers for Flatpak reference types

use super::glib::{cstr_to_string, opt_cstr_to_string, GObjectPtr};
use super::sys::*;

/// Reference kind (app or runtime)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefKind {
    /// Application
    App,
    /// Runtime
    Runtime,
}

impl RefKind {
    /// Convert from C integer
    pub fn from_int(value: i32) -> Option<Self> {
        match value {
            FLATPAK_REF_KIND_APP => Some(RefKind::App),
            FLATPAK_REF_KIND_RUNTIME => Some(RefKind::Runtime),
            _ => None,
        }
    }

    /// Convert to C integer
    pub fn to_int(self) -> i32 {
        match self {
            RefKind::App => FLATPAK_REF_KIND_APP,
            RefKind::Runtime => FLATPAK_REF_KIND_RUNTIME,
        }
    }
}

/// Base reference type
pub struct Ref {
    inner: GObjectPtr,
}

impl Ref {
    /// Create from raw pointer
    ///
    /// # Safety
    /// The pointer must be valid
    pub unsafe fn from_raw_ptr(ptr: *mut FlatpakRef) -> Self {
        Ref {
            inner: GObjectPtr::from_raw(ptr as *mut GObject),
        }
    }

    /// Get the reference name
    pub fn name(&self) -> String {
        unsafe {
            let ptr = flatpak_ref_get_name(self.as_ptr());
            cstr_to_string(ptr)
        }
    }

    /// Get the reference architecture
    pub fn arch(&self) -> String {
        unsafe {
            let ptr = flatpak_ref_get_arch(self.as_ptr());
            cstr_to_string(ptr)
        }
    }

    /// Get the reference branch
    pub fn branch(&self) -> String {
        unsafe {
            let ptr = flatpak_ref_get_branch(self.as_ptr());
            cstr_to_string(ptr)
        }
    }

    /// Get the reference commit
    pub fn commit(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_ref_get_commit(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the reference kind
    pub fn kind(&self) -> RefKind {
        unsafe {
            let kind_int = flatpak_ref_get_kind(self.as_ptr());
            RefKind::from_int(kind_int).unwrap_or(RefKind::App)
        }
    }

    /// Format the reference as a string
    pub fn format_ref(&self) -> String {
        unsafe {
            let ptr = flatpak_ref_format_ref(self.as_ptr());
            let result = cstr_to_string(ptr);
            g_free(ptr as *mut _);
            result
        }
    }

    /// Get the raw pointer
    fn as_ptr(&self) -> *mut FlatpakRef {
        self.inner.as_ptr() as *mut FlatpakRef
    }
}

impl Clone for Ref {
    fn clone(&self) -> Self {
        Ref {
            inner: self.inner.clone(),
        }
    }
}

/// Installed reference
pub struct InstalledRef {
    inner: GObjectPtr,
}

impl InstalledRef {
    /// Create from raw pointer
    ///
    /// # Safety
    /// The pointer must be valid
    pub unsafe fn from_raw_ptr(ptr: *mut FlatpakInstalledRef) -> Self {
        InstalledRef {
            inner: GObjectPtr::from_raw(ptr as *mut GObject),
        }
    }

    /// Get the reference name
    pub fn name(&self) -> String {
        unsafe {
            let ptr = flatpak_ref_get_name(self.as_ptr() as *mut FlatpakRef);
            cstr_to_string(ptr)
        }
    }

    /// Get the reference architecture
    pub fn arch(&self) -> String {
        unsafe {
            let ptr = flatpak_ref_get_arch(self.as_ptr() as *mut FlatpakRef);
            cstr_to_string(ptr)
        }
    }

    /// Get the reference branch
    pub fn branch(&self) -> String {
        unsafe {
            let ptr = flatpak_ref_get_branch(self.as_ptr() as *mut FlatpakRef);
            cstr_to_string(ptr)
        }
    }

    /// Get the reference commit
    pub fn commit(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_ref_get_commit(self.as_ptr() as *mut FlatpakRef);
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the reference kind
    pub fn kind(&self) -> RefKind {
        unsafe {
            let kind_int = flatpak_ref_get_kind(self.as_ptr() as *mut FlatpakRef);
            RefKind::from_int(kind_int).unwrap_or(RefKind::App)
        }
    }

    /// Get the origin remote
    pub fn origin(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_installed_ref_get_origin(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the latest commit
    pub fn latest_commit(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_installed_ref_get_latest_commit(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the installed size
    pub fn installed_size(&self) -> u64 {
        unsafe { flatpak_installed_ref_get_installed_size(self.as_ptr()) }
    }

    /// Check if this is the current version
    pub fn is_current(&self) -> bool {
        unsafe { flatpak_installed_ref_get_is_current(self.as_ptr()) }
    }

    /// Get the appdata name
    pub fn appdata_name(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_installed_ref_get_appdata_name(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the appdata summary
    pub fn appdata_summary(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_installed_ref_get_appdata_summary(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the appdata version
    pub fn appdata_version(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_installed_ref_get_appdata_version(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the appdata license
    pub fn appdata_license(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_installed_ref_get_appdata_license(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the raw pointer
    fn as_ptr(&self) -> *mut FlatpakInstalledRef {
        self.inner.as_ptr() as *mut FlatpakInstalledRef
    }
}

impl Clone for InstalledRef {
    fn clone(&self) -> Self {
        InstalledRef {
            inner: self.inner.clone(),
        }
    }
}

/// Remote reference
pub struct RemoteRef {
    inner: GObjectPtr,
}

impl RemoteRef {
    /// Create from raw pointer
    ///
    /// # Safety
    /// The pointer must be valid
    pub unsafe fn from_raw_ptr(ptr: *mut FlatpakRemoteRef) -> Self {
        RemoteRef {
            inner: GObjectPtr::from_raw(ptr as *mut GObject),
        }
    }

    /// Get the reference name
    pub fn name(&self) -> String {
        unsafe {
            let ptr = flatpak_ref_get_name(self.as_ptr() as *mut FlatpakRef);
            cstr_to_string(ptr)
        }
    }

    /// Get the reference architecture
    pub fn arch(&self) -> String {
        unsafe {
            let ptr = flatpak_ref_get_arch(self.as_ptr() as *mut FlatpakRef);
            cstr_to_string(ptr)
        }
    }

    /// Get the reference branch
    pub fn branch(&self) -> String {
        unsafe {
            let ptr = flatpak_ref_get_branch(self.as_ptr() as *mut FlatpakRef);
            cstr_to_string(ptr)
        }
    }

    /// Get the reference commit
    pub fn commit(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_ref_get_commit(self.as_ptr() as *mut FlatpakRef);
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the reference kind
    pub fn kind(&self) -> RefKind {
        unsafe {
            let kind_int = flatpak_ref_get_kind(self.as_ptr() as *mut FlatpakRef);
            RefKind::from_int(kind_int).unwrap_or(RefKind::App)
        }
    }

    /// Get the raw pointer
    fn as_ptr(&self) -> *mut FlatpakRemoteRef {
        self.inner.as_ptr() as *mut FlatpakRemoteRef
    }
}

impl Clone for RemoteRef {
    fn clone(&self) -> Self {
        RemoteRef {
            inner: self.inner.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ref_kind_conversion() {
        assert_eq!(RefKind::from_int(FLATPAK_REF_KIND_APP), Some(RefKind::App));
        assert_eq!(
            RefKind::from_int(FLATPAK_REF_KIND_RUNTIME),
            Some(RefKind::Runtime)
        );
        assert_eq!(RefKind::from_int(999), None);

        assert_eq!(RefKind::App.to_int(), FLATPAK_REF_KIND_APP);
        assert_eq!(RefKind::Runtime.to_int(), FLATPAK_REF_KIND_RUNTIME);
    }

    #[test]
    fn test_ref_kind_equality() {
        assert_eq!(RefKind::App, RefKind::App);
        assert_eq!(RefKind::Runtime, RefKind::Runtime);
        assert_ne!(RefKind::App, RefKind::Runtime);
    }
}

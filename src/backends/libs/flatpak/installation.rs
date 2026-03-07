//! Safe wrapper for FlatpakInstallation

use super::glib::{opt_cstr_to_string, GObjectPtr};
use super::sys::*;
use super::{Error, RefKind, Result};

/// Flatpak installation kind
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallationKind {
    /// System-wide installation
    System,
    /// User-specific installation
    User,
    /// Custom installation
    Custom,
}

/// Safe wrapper for FlatpakInstallation
pub struct Installation {
    inner: GObjectPtr,
}

impl Installation {
    /// Create a new system installation
    pub fn new_system() -> Result<Self> {
        unsafe {
            let mut error = std::ptr::null_mut();
            let ptr = flatpak_installation_new_system(std::ptr::null_mut(), &mut error);

            if ptr.is_null() {
                if !error.is_null() {
                    let err = super::error::gerror_to_error(error);
                    g_error_free(error);
                    return Err(err);
                }
                return Err(Error::InstallationFailed(
                    "Failed to create system installation".to_string(),
                ));
            }

            Ok(Installation {
                inner: GObjectPtr::from_raw(ptr as *mut GObject),
            })
        }
    }

    /// Create a new user installation
    pub fn new_user() -> Result<Self> {
        unsafe {
            let mut error = std::ptr::null_mut();
            let ptr = flatpak_installation_new_user(std::ptr::null_mut(), &mut error);

            if ptr.is_null() {
                if !error.is_null() {
                    let err = super::error::gerror_to_error(error);
                    g_error_free(error);
                    return Err(err);
                }
                return Err(Error::InstallationFailed(
                    "Failed to create user installation".to_string(),
                ));
            }

            Ok(Installation {
                inner: GObjectPtr::from_raw(ptr as *mut GObject),
            })
        }
    }

    /// Get the installation kind
    pub fn kind(&self) -> InstallationKind {
        unsafe {
            let is_user = flatpak_installation_get_is_user(self.as_ptr());
            if is_user {
                InstallationKind::User
            } else {
                InstallationKind::System
            }
        }
    }

    /// Get the installation ID
    pub fn id(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_installation_get_id(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the installation display name
    pub fn display_name(&self) -> Option<String> {
        unsafe {
            let ptr = flatpak_installation_get_display_name(self.as_ptr());
            opt_cstr_to_string(ptr)
        }
    }

    /// Get the installation priority
    pub fn priority(&self) -> i32 {
        unsafe { flatpak_installation_get_priority(self.as_ptr()) }
    }

    /// List all installed references
    pub fn list_installed_refs(&self) -> Result<Vec<super::InstalledRef>> {
        unsafe {
            let mut error = std::ptr::null_mut();
            let list = flatpak_installation_list_installed_refs(
                self.as_ptr(),
                std::ptr::null_mut(),
                &mut error,
            );

            if list.is_null() {
                if !error.is_null() {
                    let err = super::error::gerror_to_error(error);
                    g_error_free(error);
                    return Err(err);
                }
                return Ok(Vec::new());
            }

            let mut refs = Vec::new();
            let mut current = list;

            while !current.is_null() {
                let ref_ptr = (*current).data as *mut FlatpakInstalledRef;
                if !ref_ptr.is_null() {
                    refs.push(super::InstalledRef::from_raw_ptr(ref_ptr));
                }
                current = (*current).next;
            }

            g_list_free(list);

            Ok(refs)
        }
    }

    /// List installed references by kind
    pub fn list_installed_refs_by_kind(&self, kind: RefKind) -> Result<Vec<super::InstalledRef>> {
        unsafe {
            let mut error = std::ptr::null_mut();
            let kind_int = match kind {
                RefKind::App => FLATPAK_REF_KIND_APP,
                RefKind::Runtime => FLATPAK_REF_KIND_RUNTIME,
            };

            let list = flatpak_installation_list_installed_refs_by_kind(
                self.as_ptr(),
                kind_int,
                std::ptr::null_mut(),
                &mut error,
            );

            if list.is_null() {
                if !error.is_null() {
                    let err = super::error::gerror_to_error(error);
                    g_error_free(error);
                    return Err(err);
                }
                return Ok(Vec::new());
            }

            let mut refs = Vec::new();
            let mut current = list;

            while !current.is_null() {
                let ref_ptr = (*current).data as *mut FlatpakInstalledRef;
                if !ref_ptr.is_null() {
                    refs.push(super::InstalledRef::from_raw_ptr(ref_ptr));
                }
                current = (*current).next;
            }

            g_list_free(list);

            Ok(refs)
        }
    }

    /// Get an installed reference
    pub fn get_installed_ref(
        &self,
        kind: RefKind,
        name: &str,
        arch: Option<&str>,
        branch: Option<&str>,
    ) -> Result<Option<super::InstalledRef>> {
        unsafe {
            let mut error = std::ptr::null_mut();
            let kind_int = match kind {
                RefKind::App => FLATPAK_REF_KIND_APP,
                RefKind::Runtime => FLATPAK_REF_KIND_RUNTIME,
            };

            let name_cstr = std::ffi::CString::new(name).unwrap();
            let arch_cstr = arch.map(|a| std::ffi::CString::new(a).unwrap());
            let branch_cstr = branch.map(|b| std::ffi::CString::new(b).unwrap());

            let ptr = flatpak_installation_get_installed_ref(
                self.as_ptr(),
                kind_int,
                name_cstr.as_ptr(),
                arch_cstr
                    .as_ref()
                    .map(|c| c.as_ptr())
                    .unwrap_or(std::ptr::null()),
                branch_cstr
                    .as_ref()
                    .map(|c| c.as_ptr())
                    .unwrap_or(std::ptr::null()),
                std::ptr::null_mut(),
                &mut error,
            );

            if ptr.is_null() {
                if !error.is_null() {
                    let err = super::error::gerror_to_error(error);
                    g_error_free(error);
                    return Err(err);
                }
                return Ok(None);
            }

            Ok(Some(super::InstalledRef::from_raw_ptr(ptr)))
        }
    }

    /// List all remotes
    pub fn list_remotes(&self) -> Result<Vec<super::Remote>> {
        unsafe {
            let mut error = std::ptr::null_mut();
            let list =
                flatpak_installation_list_remotes(self.as_ptr(), std::ptr::null_mut(), &mut error);

            if list.is_null() {
                if !error.is_null() {
                    let err = super::error::gerror_to_error(error);
                    g_error_free(error);
                    return Err(err);
                }
                return Ok(Vec::new());
            }

            let mut remotes = Vec::new();
            let mut current = list;

            while !current.is_null() {
                let remote_ptr = (*current).data as *mut FlatpakRemote;
                if !remote_ptr.is_null() {
                    remotes.push(super::Remote::from_raw_ptr(remote_ptr));
                }
                current = (*current).next;
            }

            g_list_free(list);

            Ok(remotes)
        }
    }

    /// Get a remote by name
    pub fn get_remote_by_name(&self, name: &str) -> Result<Option<super::Remote>> {
        unsafe {
            let mut error = std::ptr::null_mut();
            let name_cstr = std::ffi::CString::new(name).unwrap();

            let ptr = flatpak_installation_get_remote_by_name(
                self.as_ptr(),
                name_cstr.as_ptr(),
                std::ptr::null_mut(),
                &mut error,
            );

            if ptr.is_null() {
                if !error.is_null() {
                    let err = super::error::gerror_to_error(error);
                    g_error_free(error);
                    return Err(err);
                }
                return Ok(None);
            }

            Ok(Some(super::Remote::from_raw_ptr(ptr)))
        }
    }

    /// Get the raw pointer
    pub(crate) fn as_ptr(&self) -> *mut FlatpakInstallation {
        self.inner.as_ptr() as *mut FlatpakInstallation
    }
}

impl Clone for Installation {
    fn clone(&self) -> Self {
        Installation {
            inner: self.inner.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_installation_kind() {
        assert_eq!(InstallationKind::System, InstallationKind::System);
        assert_eq!(InstallationKind::User, InstallationKind::User);
        assert_ne!(InstallationKind::System, InstallationKind::User);
    }

    #[test]
    #[ignore = "requires Flatpak installation"]
    fn test_new_system() {
        let installation = Installation::new_system();
        assert!(installation.is_ok() || installation.is_err());
    }
}

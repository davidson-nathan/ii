//! Safe wrapper for DPKG package

use std::ffi::{CStr, CString};
use std::marker::PhantomData;
use std::ptr::NonNull;

use super::sys;

/// Package status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageStatus {
    /// Not installed
    NotInstalled,
    /// Unpacked but not configured
    Unpacked,
    /// Partially configured
    HalfConfigured,
    /// Partially installed
    HalfInstalled,
    /// Configuration files only
    ConfigFiles,
    /// Fully installed
    Installed,
    /// Triggers pending
    TriggersPending,
    /// Triggers awaited
    TriggersAwaited,
    /// Unknown status
    Unknown,
}

impl From<sys::pkgstatus> for PackageStatus {
    fn from(status: sys::pkgstatus) -> Self {
        match status {
            sys::pkgstatus::PKG_STATUS_NOTINSTALLED => PackageStatus::NotInstalled,
            sys::pkgstatus::PKG_STATUS_UNPACKED => PackageStatus::Unpacked,
            sys::pkgstatus::PKG_STATUS_HALFCONFIGURED => PackageStatus::HalfConfigured,
            sys::pkgstatus::PKG_STATUS_HALFINSTALLED => PackageStatus::HalfInstalled,
            sys::pkgstatus::PKG_STATUS_CONFIGFILES => PackageStatus::ConfigFiles,
            sys::pkgstatus::PKG_STATUS_INSTALLED => PackageStatus::Installed,
            sys::pkgstatus::PKG_STATUS_TRIGGERSPENDING => PackageStatus::TriggersPending,
            sys::pkgstatus::PKG_STATUS_TRIGGERSAWAITED => PackageStatus::TriggersAwaited,
        }
    }
}

impl std::fmt::Display for PackageStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackageStatus::NotInstalled => write!(f, "Not Installed"),
            PackageStatus::Unpacked => write!(f, "Unpacked"),
            PackageStatus::HalfConfigured => write!(f, "Half Configured"),
            PackageStatus::HalfInstalled => write!(f, "Half Installed"),
            PackageStatus::ConfigFiles => write!(f, "Config Files"),
            PackageStatus::Installed => write!(f, "Installed"),
            PackageStatus::TriggersPending => write!(f, "Triggers Pending"),
            PackageStatus::TriggersAwaited => write!(f, "Triggers Awaited"),
            PackageStatus::Unknown => write!(f, "Unknown"),
        }
    }
}

/// Package priority
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackagePriority {
    /// Required for system to function
    Required,
    /// Important for system
    Important,
    /// Standard system components
    Standard,
    /// Optional packages
    Optional,
    /// Extra packages
    Extra,
    /// Other priority
    Other,
    /// Unknown priority
    Unknown,
}

impl From<sys::pkgpriority> for PackagePriority {
    fn from(priority: sys::pkgpriority) -> Self {
        match priority {
            sys::pkgpriority::PKG_PRIO_REQUIRED => PackagePriority::Required,
            sys::pkgpriority::PKG_PRIO_IMPORTANT => PackagePriority::Important,
            sys::pkgpriority::PKG_PRIO_STANDARD => PackagePriority::Standard,
            sys::pkgpriority::PKG_PRIO_OPTIONAL => PackagePriority::Optional,
            sys::pkgpriority::PKG_PRIO_EXTRA => PackagePriority::Extra,
            sys::pkgpriority::PKG_PRIO_OTHER => PackagePriority::Other,
            sys::pkgpriority::PKG_PRIO_UNKNOWN => PackagePriority::Unknown,
        }
    }
}

impl std::fmt::Display for PackagePriority {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackagePriority::Required => write!(f, "Required"),
            PackagePriority::Important => write!(f, "Important"),
            PackagePriority::Standard => write!(f, "Standard"),
            PackagePriority::Optional => write!(f, "Optional"),
            PackagePriority::Extra => write!(f, "Extra"),
            PackagePriority::Other => write!(f, "Other"),
            PackagePriority::Unknown => write!(f, "Unknown"),
        }
    }
}

/// Package information
pub struct Package<'a> {
    pub(crate) ptr: NonNull<sys::pkginfo>,
    pub(crate) _db: PhantomData<&'a ()>,
}

impl<'a> Package<'a> {
    /// Get package name
    pub fn name(&self) -> &'a str {
        // SAFETY: ptr is valid
        unsafe {
            let name = sys::pkg_name(self.ptr.as_ptr());
            CStr::from_ptr(name).to_str().unwrap_or("")
        }
    }

    /// Get package version
    pub fn version(&self) -> &'a str {
        // SAFETY: ptr is valid
        unsafe {
            let version = sys::pkg_version(self.ptr.as_ptr());
            CStr::from_ptr(version).to_str().unwrap_or("")
        }
    }

    /// Get package architecture
    pub fn architecture(&self) -> &'a str {
        // SAFETY: ptr is valid
        unsafe {
            let arch = sys::pkg_architecture(self.ptr.as_ptr());
            CStr::from_ptr(arch).to_str().unwrap_or("")
        }
    }

    /// Get package description
    pub fn description(&self) -> Option<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let desc = sys::pkg_description(self.ptr.as_ptr());
            if desc.is_null() {
                None
            } else {
                CStr::from_ptr(desc).to_str().ok()
            }
        }
    }

    /// Get package maintainer
    pub fn maintainer(&self) -> Option<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let maint = sys::pkg_maintainer(self.ptr.as_ptr());
            if maint.is_null() {
                None
            } else {
                CStr::from_ptr(maint).to_str().ok()
            }
        }
    }

    /// Get package section
    pub fn section(&self) -> Option<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let section = sys::pkg_section(self.ptr.as_ptr());
            if section.is_null() {
                None
            } else {
                CStr::from_ptr(section).to_str().ok()
            }
        }
    }

    /// Get package source name
    pub fn source(&self) -> Option<&'a str> {
        // SAFETY: ptr is valid
        unsafe {
            let source = sys::pkg_source(self.ptr.as_ptr());
            if source.is_null() {
                None
            } else {
                CStr::from_ptr(source).to_str().ok()
            }
        }
    }

    /// Get installed size in bytes
    #[allow(dead_code)]
    pub fn installed_size(&self) -> u64 {
        // SAFETY: ptr is valid
        unsafe { sys::pkg_installed_size(self.ptr.as_ptr()) as u64 }
    }

    /// Get package status
    pub fn status(&self) -> PackageStatus {
        // SAFETY: ptr is valid, but we can't access fields directly since it's opaque
        // This would need actual libdpkg to work properly
        PackageStatus::Unknown
    }

    /// Get package priority
    pub fn priority(&self) -> PackagePriority {
        // SAFETY: ptr is valid, but we can't access fields directly since it's opaque
        // This would need actual libdpkg to work properly
        PackagePriority::Unknown
    }

    /// Check if package is installed
    pub fn is_installed(&self) -> bool {
        matches!(self.status(), PackageStatus::Installed)
    }

    /// Compare two version strings
    ///
    /// Returns:
    /// - `< 0` if `a < b`
    /// - `0` if `a == b`
    /// - `> 0` if `a > b`
    pub fn compare_versions(a: &str, b: &str) -> std::ffi::c_int {
        let a_c = CString::new(a).unwrap_or_default();
        let b_c = CString::new(b).unwrap_or_default();

        // SAFETY: Both C strings are valid
        unsafe { sys::dpkg_version_compare(a_c.as_ptr(), b_c.as_ptr()) }
    }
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
            .field("architecture", &self.architecture())
            .finish()
    }
}

#[cfg(test)]
#[cfg(feature = "dpkg")]
mod tests {
    use super::*;

    // Test PackageStatus Display implementation
    #[test]
    fn test_package_status_display_not_installed() {
        let status = PackageStatus::NotInstalled;
        assert_eq!(format!("{}", status), "Not Installed");
    }

    #[test]
    fn test_package_status_display_installed() {
        let status = PackageStatus::Installed;
        assert_eq!(format!("{}", status), "Installed");
    }

    #[test]
    fn test_package_status_display_unknown() {
        let status = PackageStatus::Unknown;
        assert_eq!(format!("{}", status), "Unknown");
    }

    // Test PackagePriority Display implementation
    #[test]
    fn test_package_priority_display_required() {
        let priority = PackagePriority::Required;
        assert_eq!(format!("{}", priority), "Required");
    }

    #[test]
    fn test_package_priority_display_optional() {
        let priority = PackagePriority::Optional;
        assert_eq!(format!("{}", priority), "Optional");
    }

    #[test]
    fn test_package_priority_display_unknown() {
        let priority = PackagePriority::Unknown;
        assert_eq!(format!("{}", priority), "Unknown");
    }

    // Test PackageStatus enum variants
    #[test]
    fn test_package_status_variants() {
        let _ = PackageStatus::NotInstalled;
        let _ = PackageStatus::Unpacked;
        let _ = PackageStatus::HalfConfigured;
        let _ = PackageStatus::HalfInstalled;
        let _ = PackageStatus::ConfigFiles;
        let _ = PackageStatus::Installed;
        let _ = PackageStatus::TriggersPending;
        let _ = PackageStatus::TriggersAwaited;
        let _ = PackageStatus::Unknown;
    }

    // Test PackagePriority enum variants
    #[test]
    fn test_package_priority_variants() {
        let _ = PackagePriority::Required;
        let _ = PackagePriority::Important;
        let _ = PackagePriority::Standard;
        let _ = PackagePriority::Optional;
        let _ = PackagePriority::Extra;
        let _ = PackagePriority::Other;
        let _ = PackagePriority::Unknown;
    }

    // Test PackageStatus Debug implementation
    #[test]
    fn test_package_status_debug() {
        let status = PackageStatus::Installed;
        let debug_str = format!("{:?}", status);
        assert!(debug_str.contains("Installed"));
    }

    // Test PackagePriority Debug implementation
    #[test]
    fn test_package_priority_debug() {
        let priority = PackagePriority::Standard;
        let debug_str = format!("{:?}", priority);
        assert!(debug_str.contains("Standard"));
    }

    // Test PackageStatus copy
    #[test]
    fn test_package_status_copy() {
        let status = PackageStatus::Installed;
        let copied = status; // Use copy instead of clone
        assert_eq!(copied, status);
    }

    // Test PackagePriority copy
    #[test]
    fn test_package_priority_copy() {
        let priority = PackagePriority::Optional;
        let copied = priority; // Use copy instead of clone
        assert_eq!(copied, priority);
    }

    // Test PackageStatus copy
    #[test]
    fn test_package_status_copy() {
        let status = PackageStatus::Installed;
        let copied = status;
        assert_eq!(copied, status);
    }

    // Test PackagePriority copy
    #[test]
    fn test_package_priority_copy() {
        let priority = PackagePriority::Optional;
        let copied = priority;
        assert_eq!(copied, priority);
    }

    // Test Display trait for Package
    #[test]
    fn test_package_display_trait_implemented() {
        fn takes_display<T: std::fmt::Display>() {}
        takes_display::<Package<'_>>();
    }

    // Test Debug trait for Package
    #[test]
    fn test_package_debug_trait_implemented() {
        fn takes_debug<T: std::fmt::Debug>() {}
        takes_debug::<Package<'_>>();
    }
}

//! Safe wrapper for RPM package headers.

use std::ffi::{c_int, CStr};

use super::sys::*;

fn cstr_or_empty(ptr: *const std::ffi::c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        // SAFETY: pointer comes from librpm and is NUL-terminated.
        unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() }
    }
}

fn parse_dependency_values(raw: &str) -> Vec<String> {
    raw.split([',', '\n'])
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

/// Safe wrapper for RPM package header (metadata).
pub struct Package {
    header: Header,
}

impl Package {
    /// Create a package from a header.
    pub(crate) fn from_header(header: Header) -> Self {
        Package { header }
    }

    fn string_tag(&self, tag: c_int) -> String {
        // SAFETY: `self.header` is a valid linked header while `self` is alive.
        unsafe { cstr_or_empty(headerGetString(self.header, tag)) }
    }

    fn number_tag(&self, tag: c_int) -> u64 {
        // SAFETY: `self.header` is valid while `self` is alive.
        unsafe { headerGetNumber(self.header, tag) }
    }

    fn dependency_tag(&self, tag: c_int) -> Vec<String> {
        parse_dependency_values(&self.string_tag(tag))
    }

    /// Get the package name.
    pub fn name(&self) -> String {
        self.string_tag(RPMTAG_NAME)
    }

    /// Get the package version.
    pub fn version(&self) -> String {
        self.string_tag(RPMTAG_VERSION)
    }

    /// Get the package release.
    pub fn release(&self) -> String {
        self.string_tag(RPMTAG_RELEASE)
    }

    /// Get the package epoch.
    pub fn epoch(&self) -> u32 {
        self.number_tag(RPMTAG_EPOCH) as u32
    }

    /// Get the full version string (`version-release`).
    pub fn version_release(&self) -> String {
        let version = self.version();
        let release = self.release();
        if release.is_empty() {
            version
        } else {
            format!("{}-{}", version, release)
        }
    }

    /// Get the full EVR (`epoch:version-release`).
    pub fn evr(&self) -> String {
        let epoch = self.epoch();
        let vr = self.version_release();
        if epoch > 0 {
            format!("{}:{}", epoch, vr)
        } else {
            vr
        }
    }

    /// Get the package architecture.
    pub fn arch(&self) -> String {
        self.string_tag(RPMTAG_ARCH)
    }

    /// Get the package summary.
    pub fn summary(&self) -> String {
        self.string_tag(RPMTAG_SUMMARY)
    }

    /// Get the package description.
    pub fn description(&self) -> String {
        self.string_tag(RPMTAG_DESCRIPTION)
    }

    /// Get the package license.
    pub fn license(&self) -> String {
        self.string_tag(RPMTAG_LICENSE)
    }

    /// Get the package vendor.
    pub fn vendor(&self) -> String {
        self.string_tag(RPMTAG_VENDOR)
    }

    /// Get the package URL.
    pub fn url(&self) -> String {
        self.string_tag(RPMTAG_URL)
    }

    /// Get the installed package size.
    pub fn size(&self) -> u64 {
        self.number_tag(RPMTAG_SIZE)
    }

    /// Get the source RPM name.
    pub fn source_rpm(&self) -> String {
        self.string_tag(RPMTAG_SOURCERPM)
    }

    /// Get the build time (unix timestamp).
    pub fn build_time(&self) -> u64 {
        self.number_tag(RPMTAG_BUILDTIME)
    }

    /// Get the install time (unix timestamp).
    pub fn install_time(&self) -> u64 {
        self.number_tag(RPMTAG_INSTALLTIME)
    }

    /// Get the packager.
    pub fn packager(&self) -> String {
        self.string_tag(RPMTAG_PACKAGER)
    }

    /// Get the package group.
    pub fn group(&self) -> String {
        self.string_tag(RPMTAG_GROUP)
    }

    /// Get provided capability names.
    pub fn provides(&self) -> Vec<String> {
        self.dependency_tag(RPMTAG_PROVIDENAME)
    }

    /// Get required dependency names.
    pub fn requires(&self) -> Vec<String> {
        self.dependency_tag(RPMTAG_REQUIRENAME)
    }

    /// Get conflicting package names.
    pub fn conflicts(&self) -> Vec<String> {
        self.dependency_tag(RPMTAG_CONFLICTNAME)
    }

    /// Get obsoleted package names.
    pub fn obsoletes(&self) -> Vec<String> {
        self.dependency_tag(RPMTAG_OBSOLETENAME)
    }

    /// Get recommended package names.
    pub fn recommends(&self) -> Vec<String> {
        self.dependency_tag(RPMTAG_RECOMMENDNAME)
    }

    /// Get suggested package names.
    pub fn suggests(&self) -> Vec<String> {
        self.dependency_tag(RPMTAG_SUGGESTNAME)
    }

    /// Check if a tag exists.
    pub fn has_tag(&self, tag: c_int) -> bool {
        // SAFETY: `self.header` is valid while `self` is alive.
        unsafe { headerIsEntry(self.header, tag) != 0 }
    }

    /// Get full NEVRA (epoch/version-release.arch).
    pub fn nevra(&self) -> String {
        format!("{}.{}", self.evr(), self.arch())
    }

    /// Get full package identity including name and version fields.
    pub fn full_name(&self) -> String {
        let epoch = self.epoch();
        if epoch > 0 {
            format!("{}-{}:{}", self.name(), epoch, self.version_release())
        } else {
            format!("{}-{}", self.name(), self.version_release())
        }
    }
}

impl Drop for Package {
    fn drop(&mut self) {
        // SAFETY: `self.header` is a linked header owned by this wrapper.
        unsafe {
            headerFree(self.header);
        }
    }
}

impl Clone for Package {
    fn clone(&self) -> Self {
        // SAFETY: `headerLink` increments header refcount for shared ownership.
        let linked = unsafe { headerLink(self.header) };
        Package { header: linked }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_dependency_values() {
        let values = parse_dependency_values("glibc, bash\ncoreutils");
        assert_eq!(values, vec!["glibc", "bash", "coreutils"]);
    }

    #[test]
    fn test_parse_dependency_values_empty() {
        assert!(parse_dependency_values("\n, ,").is_empty());
    }
}

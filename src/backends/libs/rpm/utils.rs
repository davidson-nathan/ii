//! Utility functions for RPM operations.

use std::ffi::{CStr, CString};

use super::sys::*;
use super::Error;

/// Compare two version strings.
///
/// Returns:
/// - negative if `v1 < v2`
/// - zero if `v1 == v2`
/// - positive if `v1 > v2`
pub fn vercmp(v1: &str, v2: &str) -> Result<i32, Error> {
    let v1_cstr = CString::new(v1).map_err(|_| Error::invalid_cstring("version v1"))?;
    let v2_cstr = CString::new(v2).map_err(|_| Error::invalid_cstring("version v2"))?;

    // SAFETY: both inputs are valid C strings.
    let result = unsafe { rpmverCmp(v1_cstr.as_ptr(), v2_cstr.as_ptr()) };
    Ok(result)
}

/// Check if `v1` is less than `v2`.
pub fn verlt(v1: &str, v2: &str) -> Result<bool, Error> {
    Ok(vercmp(v1, v2)? < 0)
}

/// Check if `v1` is less than or equal to `v2`.
pub fn verle(v1: &str, v2: &str) -> Result<bool, Error> {
    Ok(vercmp(v1, v2)? <= 0)
}

/// Check if `v1` is greater than `v2`.
pub fn vergt(v1: &str, v2: &str) -> Result<bool, Error> {
    Ok(vercmp(v1, v2)? > 0)
}

/// Check if `v1` is greater than or equal to `v2`.
pub fn verge(v1: &str, v2: &str) -> Result<bool, Error> {
    Ok(vercmp(v1, v2)? >= 0)
}

/// Check if `v1` equals `v2`.
pub fn vereq(v1: &str, v2: &str) -> Result<bool, Error> {
    Ok(vercmp(v1, v2)? == 0)
}

/// Get the librpm version.
pub fn get_rpm_version() -> Option<String> {
    let cstr = CString::new("%{rpmversion}").ok()?;

    // SAFETY: input is a valid macro expression; result is null or allocated C string.
    let version = unsafe { rpmExpand(cstr.as_ptr()) };
    if version.is_null() {
        return None;
    }

    // SAFETY: `version` is non-null and points to NUL-terminated output from librpm.
    let result = unsafe { CStr::from_ptr(version).to_string_lossy().into_owned() };

    // SAFETY: `version` was allocated by librpm and must be released with `rpmFreeString`.
    unsafe {
        rpmFreeString(version);
    }

    Some(result)
}

/// Set the RPM library verbosity.
pub fn set_verbosity(level: i32) {
    // SAFETY: librpm accepts any known log level integer.
    unsafe {
        rpmSetVerbosity(level);
    }
}

/// Set debug verbosity.
pub fn set_debug() {
    set_verbosity(RPMLOG_DEBUG);
}

/// Set info verbosity.
pub fn set_info() {
    set_verbosity(RPMLOG_INFO);
}

/// Set warning verbosity.
pub fn set_warning() {
    set_verbosity(RPMLOG_WARNING);
}

/// Set error verbosity.
pub fn set_error() {
    set_verbosity(RPMLOG_ERR);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vercmp_rejects_invalid_input() {
        let result = vercmp("1.0\0", "1.0");
        assert!(matches!(result, Err(Error::InvalidPackage(_))));
    }

    #[test]
    fn test_constants() {
        assert_eq!(RPMLOG_EMERG, 0);
        assert_eq!(RPMLOG_ERR, 3);
        assert_eq!(RPMLOG_WARNING, 4);
    }
}

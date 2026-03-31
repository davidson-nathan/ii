//! Error types for Flatpak operations

use std::ffi::CStr;
use std::fmt;

use super::sys::*;

/// Flatpak library error
#[derive(Debug)]
pub enum Error {
    /// Installation failed
    InstallationFailed(String),
    /// Uninstall failed
    UninstallFailed(String),
    /// Update failed
    UpdateFailed(String),
    /// Transaction failed
    TransactionFailed(String),
    /// Remote not found
    RemoteNotFound(String),
    /// Reference not found
    RefNotFound(String),
    /// Invalid reference
    InvalidRef(String),
    /// Cancellation failed
    CancellationFailed(String),
    /// Out of memory
    OutOfMemory,
    /// Other error
    Other(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InstallationFailed(msg) => write!(f, "Installation failed: {}", msg),
            Error::UninstallFailed(msg) => write!(f, "Uninstall failed: {}", msg),
            Error::UpdateFailed(msg) => write!(f, "Update failed: {}", msg),
            Error::TransactionFailed(msg) => write!(f, "Transaction failed: {}", msg),
            Error::RemoteNotFound(name) => write!(f, "Remote not found: {}", name),
            Error::RefNotFound(ref_) => write!(f, "Reference not found: {}", ref_),
            Error::InvalidRef(ref_) => write!(f, "Invalid reference: {}", ref_),
            Error::CancellationFailed(msg) => write!(f, "Cancellation failed: {}", msg),
            Error::OutOfMemory => write!(f, "Out of memory"),
            Error::Other(msg) => write!(f, "Flatpak error: {}", msg),
        }
    }
}

impl std::error::Error for Error {}

/// Result type for Flatpak operations
pub type Result<T> = std::result::Result<T, Error>;

/// Convert a raw GError to Error
///
/// # Safety
/// The error pointer must be valid or null
pub unsafe fn gerror_to_error(error: *mut GError) -> Error {
    if error.is_null() {
        return Error::Other("Unknown error".to_string());
    }

    let domain = (*error).domain;
    let code = (*error).code;
    let message = if (*error).message.is_null() {
        String::new()
    } else {
        CStr::from_ptr((*error).message)
            .to_str()
            .unwrap_or("")
            .to_string()
    };

    // Map common error codes to specific error types
    match code {
        0 => Error::InstallationFailed(message),
        1 => Error::UninstallFailed(message),
        2 => Error::UpdateFailed(message),
        3 => Error::TransactionFailed(message),
        4 => Error::RemoteNotFound(message),
        5 => Error::RefNotFound(message),
        6 => Error::InvalidRef(message),
        7 => Error::CancellationFailed(message),
        _ => Error::Other(format!(
            "Domain: {}, Code: {}, Message: {}",
            domain, code, message
        )),
    }
}

/// Convert a GError to Result, clearing the error
///
/// # Safety
/// The error pointer must be valid or null
pub unsafe fn gerror_to_result<T>(error: *mut *mut GError, success: bool) -> Result<T> {
    if success {
        // Return a dummy value - caller should replace this
        return Err(Error::Other("Placeholder error".to_string()));
    }

    if error.is_null() || (*error).is_null() {
        return Err(Error::Other("Unknown error".to_string()));
    }

    let err = gerror_to_error(*error);

    // Free the error
    g_error_free(*error);
    *error = std::ptr::null_mut();

    Err(err)
}

/// Check if a raw pointer is null and convert to Result
///
/// # Safety
/// The pointer must be valid or null
pub unsafe fn ptr_to_result<T>(ptr: *mut T, error: *mut GError) -> Result<*mut T> {
    if ptr.is_null() {
        if !error.is_null() {
            let err = gerror_to_error(error as *mut GError);
            g_error_free(error as *mut GError);
            return Err(err);
        }
        return Err(Error::OutOfMemory);
    }

    Ok(ptr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = Error::InstallationFailed("test error".to_string());
        assert_eq!(format!("{}", err), "Installation failed: test error");

        let err = Error::RemoteNotFound("flathub".to_string());
        assert_eq!(format!("{}", err), "Remote not found: flathub");
    }

    #[test]
    fn test_ref_not_found() {
        let err = Error::RefNotFound("app/com.example.App".to_string());
        assert!(matches!(err, Error::RefNotFound(_)));
    }

    #[test]
    fn test_invalid_ref() {
        let err = Error::InvalidRef("invalid-ref-format".to_string());
        assert!(matches!(err, Error::InvalidRef(_)));
    }
}

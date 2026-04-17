//! Error types for DPKG operations

use std::ffi::CStr;
use std::fmt;

use super::sys;

/// Result type for DPKG operations
pub type Result<T> = std::result::Result<T, Error>;

/// Error type for DPKG operations
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No error
    Ok,
    /// Warning
    Warning(String),
    /// Error
    Error(String),
    /// Fatal error
    Fatal(String),
    /// Package not found
    PackageNotFound(String),
    /// Invalid package name
    InvalidPackageName,
    /// Invalid version
    InvalidVersion,
    /// Database error
    DatabaseError(String),
    /// IO error
    IoError(String),
    /// Parse error
    ParseError(String),
    /// Unknown error
    Unknown(i32),
}

impl Error {
    /// Get error message
    pub fn message(&self) -> &str {
        match self {
            Error::Ok => "No error",
            Error::Warning(_) => "Warning",
            Error::Error(_) => "Error",
            Error::Fatal(_) => "Fatal error",
            Error::PackageNotFound(_) => "Package not found",
            Error::InvalidPackageName => "Invalid package name",
            Error::InvalidVersion => "Invalid version",
            Error::DatabaseError(_) => "Database error",
            Error::IoError(_) => "IO error",
            Error::ParseError(_) => "Parse error",
            Error::Unknown(_) => "Unknown error",
        }
    }

    /// Create error from dpkg_error
    ///
    /// # Safety
    ///
    /// The `err` pointer must be either null or point to a valid `dpkg_error` struct.
    /// If non-null, the `msg` field must be a valid pointer to a null-terminated C string
    /// or be null.
    #[allow(dead_code)]
    pub unsafe fn from_dpkg_error(err: *const sys::dpkg_error) -> Self {
        if err.is_null() {
            return Error::Unknown(-1);
        }

        let msg = if (*err).msg.is_null() {
            String::new()
        } else {
            CStr::from_ptr((*err).msg).to_string_lossy().into_owned()
        };

        match (*err).type_ {
            sys::DPKG_ERROR_OK => Error::Ok,
            sys::DPKG_ERROR_WARNING => Error::Warning(msg),
            sys::DPKG_ERROR_ERROR => Error::Error(msg),
            sys::DPKG_ERROR_FATAL => Error::Fatal(msg),
            _ => Error::Unknown((*err).type_),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Ok => write!(f, "No error"),
            Error::Warning(msg) => write!(f, "Warning: {}", msg),
            Error::Error(msg) => write!(f, "Error: {}", msg),
            Error::Fatal(msg) => write!(f, "Fatal: {}", msg),
            Error::PackageNotFound(name) => write!(f, "Package not found: {}", name),
            Error::InvalidPackageName => write!(f, "Invalid package name"),
            Error::InvalidVersion => write!(f, "Invalid version"),
            Error::DatabaseError(msg) => write!(f, "Database error: {}", msg),
            Error::IoError(msg) => write!(f, "IO error: {}", msg),
            Error::ParseError(msg) => write!(f, "Parse error: {}", msg),
            Error::Unknown(code) => write!(f, "Unknown error: {}", code),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Error::IoError(err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_message_ok() {
        let err = Error::Ok;
        assert_eq!(err.message(), "No error");
    }

    #[test]
    fn test_error_message_invalid_package_name() {
        let err = Error::InvalidPackageName;
        assert_eq!(err.message(), "Invalid package name");
    }

    #[test]
    fn test_error_message_package_not_found() {
        let err = Error::PackageNotFound("bash".to_string());
        assert_eq!(err.message(), "Package not found");
    }

    #[test]
    fn test_error_display_ok() {
        let err = Error::Ok;
        assert_eq!(format!("{}", err), "No error");
    }

    #[test]
    fn test_error_display_warning() {
        let err = Error::Warning("test warning".to_string());
        assert_eq!(format!("{}", err), "Warning: test warning");
    }

    #[test]
    fn test_error_display_error() {
        let err = Error::Error("test error".to_string());
        assert_eq!(format!("{}", err), "Error: test error");
    }

    #[test]
    fn test_error_display_fatal() {
        let err = Error::Fatal("fatal error".to_string());
        assert_eq!(format!("{}", err), "Fatal: fatal error");
    }

    #[test]
    fn test_error_display_package_not_found() {
        let err = Error::PackageNotFound("bash".to_string());
        assert_eq!(format!("{}", err), "Package not found: bash");
    }

    #[test]
    fn test_error_display_invalid_package_name() {
        let err = Error::InvalidPackageName;
        assert_eq!(format!("{}", err), "Invalid package name");
    }

    #[test]
    fn test_error_display_invalid_version() {
        let err = Error::InvalidVersion;
        assert_eq!(format!("{}", err), "Invalid version");
    }

    #[test]
    fn test_error_display_database_error() {
        let err = Error::DatabaseError("db error".to_string());
        assert_eq!(format!("{}", err), "Database error: db error");
    }

    #[test]
    fn test_error_display_io_error() {
        let err = Error::IoError("io error".to_string());
        assert_eq!(format!("{}", err), "IO error: io error");
    }

    #[test]
    fn test_error_display_parse_error() {
        let err = Error::ParseError("parse error".to_string());
        assert_eq!(format!("{}", err), "Parse error: parse error");
    }

    #[test]
    fn test_error_display_unknown() {
        let err = Error::Unknown(999);
        assert_eq!(format!("{}", err), "Unknown error: 999");
    }

    #[test]
    fn test_error_eq() {
        assert_eq!(Error::Ok, Error::Ok);
        assert_eq!(Error::InvalidPackageName, Error::InvalidPackageName);
        assert_eq!(
            Error::PackageNotFound("bash".to_string()),
            Error::PackageNotFound("bash".to_string())
        );
        assert_ne!(Error::Ok, Error::InvalidPackageName);
    }

    #[test]
    fn test_error_clone() {
        let err = Error::Warning("test".to_string());
        let cloned = err.clone();
        assert_eq!(err, cloned);
    }

    #[test]
    fn test_error_debug() {
        let err = Error::Ok;
        let debug_str = format!("{:?}", err);
        assert!(debug_str.contains("Ok"));
    }
}

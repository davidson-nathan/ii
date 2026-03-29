//! Error types for RPM operations.

use std::fmt;

use super::sys;

/// RPM library error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Failed to initialize RPM library.
    InitFailed(String),
    /// Transaction failed.
    TransactionFailed(String),
    /// Database error.
    DatabaseFailed(String),
    /// Package not found.
    PackageNotFound(String),
    /// Invalid package metadata or input.
    InvalidPackage(String),
    /// Dependency error.
    DependencyFailed(String),
    /// Version comparison error.
    VersionError(String),
    /// Out of memory.
    OutOfMemory,
    /// Other error.
    Other(String),
}

impl Error {
    /// Return the human-readable message for this error.
    pub fn message(&self) -> String {
        self.to_string()
    }

    /// Convert interior NUL errors to a domain error.
    pub(crate) fn invalid_cstring(context: &str) -> Self {
        Self::InvalidPackage(format!("{} contains an interior NUL byte", context))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InitFailed(msg) => write!(f, "RPM init failed: {}", msg),
            Self::TransactionFailed(msg) => write!(f, "Transaction failed: {}", msg),
            Self::DatabaseFailed(msg) => write!(f, "Database error: {}", msg),
            Self::PackageNotFound(name) => write!(f, "Package not found: {}", name),
            Self::InvalidPackage(msg) => write!(f, "Invalid package: {}", msg),
            Self::DependencyFailed(msg) => write!(f, "Dependency error: {}", msg),
            Self::VersionError(msg) => write!(f, "Version error: {}", msg),
            Self::OutOfMemory => write!(f, "Out of memory"),
            Self::Other(msg) => write!(f, "RPM error: {}", msg),
        }
    }
}

impl std::error::Error for Error {}

/// Result type for RPM operations.
pub type Result<T> = std::result::Result<T, Error>;

/// Convert RPM return code to [`Error`].
pub fn rpmrc_to_error(rc: i32, context: &str) -> Result<()> {
    match rc {
        sys::RPMRC_OK => Ok(()),
        sys::RPMRC_NOTFOUND => Err(Error::PackageNotFound(context.to_string())),
        sys::RPMRC_FAIL => Err(Error::TransactionFailed(context.to_string())),
        sys::RPMRC_NOTTRUSTED => Err(Error::TransactionFailed(format!(
            "{}: package is not trusted",
            context
        ))),
        sys::RPMRC_NOKEY => Err(Error::TransactionFailed(format!(
            "{}: missing key",
            context
        ))),
        _ => Err(Error::Other(format!(
            "{}: unknown error code {}",
            context, rc
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = Error::InitFailed("test error".to_string());
        assert_eq!(format!("{}", err), "RPM init failed: test error");

        let err = Error::PackageNotFound("vim".to_string());
        assert_eq!(format!("{}", err), "Package not found: vim");
    }

    #[test]
    fn test_rpmrc_to_error() {
        assert!(rpmrc_to_error(sys::RPMRC_OK, "test").is_ok());
        assert!(rpmrc_to_error(sys::RPMRC_NOTFOUND, "test").is_err());
        assert!(rpmrc_to_error(sys::RPMRC_FAIL, "test").is_err());
    }

    #[test]
    fn test_invalid_cstring_message() {
        let err = Error::invalid_cstring("package name");
        assert!(err.message().contains("interior NUL"));
    }
}

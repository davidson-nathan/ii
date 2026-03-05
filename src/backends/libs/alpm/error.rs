//! Error types for ALPM operations

use std::ffi::CStr;
use std::fmt;

use super::sys::alpm_errno_t;

/// Result type for ALPM operations
pub type Result<T> = std::result::Result<T, Error>;

/// Error type for ALPM operations
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No error
    Ok,
    /// Memory allocation failed
    Memory,
    /// System error
    System,
    /// Permission denied
    BadPerms,
    /// Not a file
    NotAFile,
    /// Not a directory
    NotADir,
    /// Wrong arguments
    WrongArgs,
    /// Insufficient disk space
    DiskSpace,
    /// Handle error
    Handle,
    /// Handle is null
    HandleNull,
    /// Handle is not null
    HandleNotNull,
    /// Handle is locked
    HandleLock,
    /// Failed to open database
    DbOpen,
    /// Failed to create database
    DbCreate,
    /// Database is null
    DbNull,
    /// Database is not null
    DbNotNull,
    /// Database not found
    DbNotFound,
    /// Failed to write database
    DbWrite,
    /// Failed to remove database
    DbRemove,
    /// Server error
    Server,
    /// Package not found
    PkgNotFound,
    /// Package ignored
    PkgIgnored,
    /// Invalid package
    PkgInvalid,
    /// Failed to open package
    PkgOpen,
    /// Cannot remove package
    PkgCantRemove,
    /// Invalid package name
    PkgInvalidName,
    /// Invalid package version
    PkgInvalidVersion,
    /// Repository not found
    PkgRepoNotFound,
    /// Transaction is null
    TransNull,
    /// Transaction is not null
    TransNotNull,
    /// Failed to prepare transaction
    TransPrep,
    /// Transaction aborted
    TransAbort,
    /// Invalid transaction type
    TransType,
    /// Transaction not prepared
    TransNotPrepared,
    /// Transaction prune failed
    TransPrune,
    /// Failed to commit transaction
    TransCommit,
    /// Hook error
    Hook,
    /// Unknown error
    Unknown(i32),
}

impl Error {
    /// Get error message from ALPM
    pub fn message(&self) -> &'static str {
        match self {
            Error::Ok => "No error",
            Error::Memory => "Memory allocation failed",
            Error::System => "System error",
            Error::BadPerms => "Permission denied",
            Error::NotAFile => "Not a file",
            Error::NotADir => "Not a directory",
            Error::WrongArgs => "Wrong arguments",
            Error::DiskSpace => "Insufficient disk space",
            Error::Handle => "Handle error",
            Error::HandleNull => "Handle is null",
            Error::HandleNotNull => "Handle is not null",
            Error::HandleLock => "Handle is locked",
            Error::DbOpen => "Failed to open database",
            Error::DbCreate => "Failed to create database",
            Error::DbNull => "Database is null",
            Error::DbNotNull => "Database is not null",
            Error::DbNotFound => "Database not found",
            Error::DbWrite => "Failed to write database",
            Error::DbRemove => "Failed to remove database",
            Error::Server => "Server error",
            Error::PkgNotFound => "Package not found",
            Error::PkgIgnored => "Package ignored",
            Error::PkgInvalid => "Invalid package",
            Error::PkgOpen => "Failed to open package",
            Error::PkgCantRemove => "Cannot remove package",
            Error::PkgInvalidName => "Invalid package name",
            Error::PkgInvalidVersion => "Invalid package version",
            Error::PkgRepoNotFound => "Repository not found",
            Error::TransNull => "Transaction is null",
            Error::TransNotNull => "Transaction is not null",
            Error::TransPrep => "Failed to prepare transaction",
            Error::TransAbort => "Transaction aborted",
            Error::TransType => "Invalid transaction type",
            Error::TransNotPrepared => "Transaction not prepared",
            Error::TransPrune => "Transaction prune failed",
            Error::TransCommit => "Failed to commit transaction",
            Error::Hook => "Hook error",
            Error::Unknown(_) => "Unknown error",
        }
    }
}

impl From<alpm_errno_t> for Error {
    fn from(err: alpm_errno_t) -> Self {
        match err {
            alpm_errno_t::ALPM_ERR_OK => Error::Ok,
            alpm_errno_t::ALPM_ERR_MEMORY => Error::Memory,
            alpm_errno_t::ALPM_ERR_SYSTEM => Error::System,
            alpm_errno_t::ALPM_ERR_BADPERMS => Error::BadPerms,
            alpm_errno_t::ALPM_ERR_NOT_A_FILE => Error::NotAFile,
            alpm_errno_t::ALPM_ERR_NOT_A_DIR => Error::NotADir,
            alpm_errno_t::ALPM_ERR_WRONG_ARGS => Error::WrongArgs,
            alpm_errno_t::ALPM_ERR_DISK_SPACE => Error::DiskSpace,
            alpm_errno_t::ALPM_ERR_HANDLE => Error::Handle,
            alpm_errno_t::ALPM_ERR_HANDLE_NULL => Error::HandleNull,
            alpm_errno_t::ALPM_ERR_HANDLE_NOT_NULL => Error::HandleNotNull,
            alpm_errno_t::ALPM_ERR_HANDLE_LOCK => Error::HandleLock,
            alpm_errno_t::ALPM_ERR_DB_OPEN => Error::DbOpen,
            alpm_errno_t::ALPM_ERR_DB_CREATE => Error::DbCreate,
            alpm_errno_t::ALPM_ERR_DB_NULL => Error::DbNull,
            alpm_errno_t::ALPM_ERR_DB_NOT_NULL => Error::DbNotNull,
            alpm_errno_t::ALPM_ERR_DB_NOT_FOUND => Error::DbNotFound,
            alpm_errno_t::ALPM_ERR_DB_WRITE => Error::DbWrite,
            alpm_errno_t::ALPM_ERR_DB_REMOVE => Error::DbRemove,
            alpm_errno_t::ALPM_ERR_SERVER => Error::Server,
            alpm_errno_t::ALPM_ERR_PKG_NOT_FOUND => Error::PkgNotFound,
            alpm_errno_t::ALPM_ERR_PKG_IGNORED => Error::PkgIgnored,
            alpm_errno_t::ALPM_ERR_PKG_INVALID => Error::PkgInvalid,
            alpm_errno_t::ALPM_ERR_PKG_OPEN => Error::PkgOpen,
            alpm_errno_t::ALPM_ERR_PKG_CANT_REMOVE => Error::PkgCantRemove,
            alpm_errno_t::ALPM_ERR_PKG_INVALID_NAME => Error::PkgInvalidName,
            alpm_errno_t::ALPM_ERR_PKG_INVALID_VERSION => Error::PkgInvalidVersion,
            alpm_errno_t::ALPM_ERR_PKG_REPO_NOT_FOUND => Error::PkgRepoNotFound,
            alpm_errno_t::ALPM_ERR_TRANS_NULL => Error::TransNull,
            alpm_errno_t::ALPM_ERR_TRANS_NOT_NULL => Error::TransNotNull,
            alpm_errno_t::ALPM_ERR_TRANS_PREP => Error::TransPrep,
            alpm_errno_t::ALPM_ERR_TRANS_ABORT => Error::TransAbort,
            alpm_errno_t::ALPM_ERR_TRANS_TYPE => Error::TransType,
            alpm_errno_t::ALPM_ERR_TRANS_NOT_PREPARED => Error::TransNotPrepared,
            alpm_errno_t::ALPM_ERR_TRANS_PRUNE => Error::TransPrune,
            alpm_errno_t::ALPM_ERR_TRANS_COMMIT => Error::TransCommit,
            alpm_errno_t::ALPM_ERR_HOOK => Error::Hook,
            _ => Error::Unknown(err as i32),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message())
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_message_ok() {
        let err = Error::Ok;
        assert_eq!(err.message(), "No error");
    }

    #[test]
    fn test_error_message_memory() {
        let err = Error::Memory;
        assert_eq!(err.message(), "Memory allocation failed");
    }

    #[test]
    fn test_error_message_pkg_not_found() {
        let err = Error::PkgNotFound;
        assert_eq!(err.message(), "Package not found");
    }

    #[test]
    fn test_error_message_db_not_found() {
        let err = Error::DbNotFound;
        assert_eq!(err.message(), "Database not found");
    }

    #[test]
    fn test_error_unknown() {
        let err = Error::Unknown(999);
        assert_eq!(err.message(), "Unknown error");
    }

    #[test]
    fn test_error_debug() {
        let err = Error::Ok;
        let debug_str = format!("{:?}", err);
        assert!(debug_str.contains("Ok"));
    }

    #[test]
    fn test_error_clone() {
        let err = Error::Ok;
        let cloned = err.clone();
        assert_eq!(cloned, err);
    }

    #[test]
    fn test_error_display() {
        let err = Error::Memory;
        let display_str = format!("{}", err);
        assert_eq!(display_str, "Memory allocation failed");
    }

    #[test]
    fn test_error_eq() {
        assert_eq!(Error::Ok, Error::Ok);
        assert_eq!(Error::Memory, Error::Memory);
        assert_ne!(Error::Ok, Error::Memory);
    }
}

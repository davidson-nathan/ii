//! Utility types and functions

use super::sys;

bitflags::bitflags! {
    /// Signature verification level
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SigLevel: i32 {
        /// Use default signature level
        const DEFAULT = sys::ALPM_SIG_USE_DEFAULT;
        /// Verify package signatures
        const PACKAGE = sys::ALPM_SIG_PACKAGE;
        /// Package signatures are optional
        const PACKAGE_OPTIONAL = sys::ALPM_SIG_PACKAGE_OPTIONAL;
        /// Accept marginal package signatures
        const PACKAGE_MARGINAL_OK = sys::ALPM_SIG_PACKAGE_MARGINAL_OK;
        /// Accept unknown package signatures
        const PACKAGE_UNKNOWN_OK = sys::ALPM_SIG_PACKAGE_UNKNOWN_OK;
        /// Verify database signatures
        const DATABASE = sys::ALPM_SIG_DATABASE;
        /// Database signatures are optional
        const DATABASE_OPTIONAL = sys::ALPM_SIG_DATABASE_OPTIONAL;
        /// Accept marginal database signatures
        const DATABASE_MARGINAL_OK = sys::ALPM_SIG_DATABASE_MARGINAL_OK;
        /// Accept unknown database signatures
        const DATABASE_UNKNOWN_OK = sys::ALPM_SIG_DATABASE_UNKNOWN_OK;
    }
}

impl Default for SigLevel {
    fn default() -> Self {
        SigLevel::DEFAULT
    }
}

impl SigLevel {
    /// Create a new signature level for packages
    pub fn package() -> Self {
        SigLevel::PACKAGE | SigLevel::PACKAGE_OPTIONAL
    }

    /// Create a new signature level for databases
    pub fn database() -> Self {
        SigLevel::DATABASE | SigLevel::DATABASE_OPTIONAL
    }
}

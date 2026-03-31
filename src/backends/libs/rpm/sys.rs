//! Raw FFI bindings for librpm.
//!
//! This module contains unsafe raw bindings to the C library.
//! Do not use directly; use the safe wrappers instead.

#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::{c_char, c_int, c_void};

/// Opaque transaction set.
#[repr(C)]
#[allow(non_camel_case_types)]
pub struct rpmts_s {
    _private: [u8; 0],
}

/// Opaque package database.
#[repr(C)]
#[allow(non_camel_case_types)]
pub struct rpmdb_s {
    _private: [u8; 0],
}

/// Opaque package header.
#[repr(C)]
#[allow(non_camel_case_types)]
pub struct headerToken_s {
    _private: [u8; 0],
}

/// Opaque database match iterator.
#[repr(C)]
#[allow(non_camel_case_types)]
pub struct rpmdbMatchIterator_s {
    _private: [u8; 0],
}

/// Opaque transaction element.
#[repr(C)]
#[allow(non_camel_case_types)]
pub struct rpmte_s {
    _private: [u8; 0],
}

/// Opaque dependency set.
#[repr(C)]
#[allow(non_camel_case_types)]
pub struct rpmds_s {
    _private: [u8; 0],
}

/// Transaction set pointer.
#[allow(non_camel_case_types)]
pub type rpmts = *mut rpmts_s;

/// Database pointer.
#[allow(non_camel_case_types)]
pub type rpmdb = *mut rpmdb_s;

/// Header pointer.
#[allow(non_camel_case_types)]
pub type Header = *mut headerToken_s;

/// Database match iterator pointer.
#[allow(non_camel_case_types)]
pub type rpmdbMatchIterator = *mut rpmdbMatchIterator_s;

/// Transaction element pointer.
#[allow(non_camel_case_types)]
pub type rpmte = *mut rpmte_s;

/// Dependency set pointer.
#[allow(non_camel_case_types)]
pub type rpmds = *mut rpmds_s;

// ============================================================================
// Header Tag Constants
// ============================================================================

/// Header tag: package name.
pub const RPMTAG_NAME: c_int = 1000;
/// Header tag: package version.
pub const RPMTAG_VERSION: c_int = 1001;
/// Header tag: package release.
pub const RPMTAG_RELEASE: c_int = 1002;
/// Header tag: package epoch.
pub const RPMTAG_EPOCH: c_int = 1003;
/// Header tag: package summary.
pub const RPMTAG_SUMMARY: c_int = 1004;
/// Header tag: package description.
pub const RPMTAG_DESCRIPTION: c_int = 1005;
/// Header tag: build time.
pub const RPMTAG_BUILDTIME: c_int = 1006;
/// Header tag: build host.
pub const RPMTAG_BUILDHOST: c_int = 1007;
/// Header tag: install time.
pub const RPMTAG_INSTALLTIME: c_int = 1008;
/// Header tag: package size.
pub const RPMTAG_SIZE: c_int = 1009;
/// Header tag: package vendor.
pub const RPMTAG_VENDOR: c_int = 1011;
/// Header tag: package license.
pub const RPMTAG_LICENSE: c_int = 1014;
/// Header tag: package packager.
pub const RPMTAG_PACKAGER: c_int = 1015;
/// Header tag: package group.
pub const RPMTAG_GROUP: c_int = 1016;
/// Header tag: package URL.
pub const RPMTAG_URL: c_int = 1020;
/// Header tag: package architecture.
pub const RPMTAG_ARCH: c_int = 1022;
/// Header tag: source RPM.
pub const RPMTAG_SOURCERPM: c_int = 1044;
/// Header tag: provides.
pub const RPMTAG_PROVIDENAME: c_int = 1047;
/// Header tag: requires.
pub const RPMTAG_REQUIRENAME: c_int = 1049;
/// Header tag: conflicts.
pub const RPMTAG_CONFLICTNAME: c_int = 1054;
/// Header tag: obsoletes.
pub const RPMTAG_OBSOLETENAME: c_int = 1090;
/// Header tag: file names.
pub const RPMTAG_FILENAMES: c_int = 5000;
/// Header tag: file sizes.
pub const RPMTAG_FILESIZES: c_int = 5001;
/// Header tag: file modes.
pub const RPMTAG_FILEMODES: c_int = 5003;
/// Header tag: recommends.
pub const RPMTAG_RECOMMENDNAME: c_int = 5046;
/// Header tag: suggests.
pub const RPMTAG_SUGGESTNAME: c_int = 5047;
/// Header tag: supplements.
pub const RPMTAG_SUPPLEMENTNAME: c_int = 5048;
/// Header tag: enhances.
pub const RPMTAG_ENHANCENAME: c_int = 5049;

// ============================================================================
// Transaction Flags
// ============================================================================

/// No flags.
pub const RPMTRANS_FLAG_NONE: c_int = 0;
/// Test mode (don't actually install).
pub const RPMTRANS_FLAG_TEST: c_int = 1 << 0;
/// Build problems.
pub const RPMTRANS_FLAG_BUILD_PROBS: c_int = 1 << 1;
/// Don't run scripts.
pub const RPMTRANS_FLAG_NOSCRIPTS: c_int = 1 << 2;
/// Don't run triggers.
pub const RPMTRANS_FLAG_NOTRIGGERS: c_int = 1 << 3;
/// Don't install docs.
pub const RPMTRANS_FLAG_NODOCS: c_int = 1 << 4;
/// Install all files.
pub const RPMTRANS_FLAG_ALLFILES: c_int = 1 << 5;
/// Keep obsolete packages.
pub const RPMTRANS_FLAG_KEEPOBSOLETE: c_int = 1 << 6;
/// Don't install file contexts.
pub const RPMTRANS_FLAG_NOCONTEXTS: c_int = 1 << 7;
/// Don't install capabilities.
pub const RPMTRANS_FLAG_NOCAPS: c_int = 1 << 8;
/// Skip pre-transaction script.
pub const RPMTRANS_FLAG_NOPRETRANS: c_int = 1 << 9;
/// Skip post-transaction script.
pub const RPMTRANS_FLAG_NOPOSTTRANS: c_int = 1 << 10;
/// Skip pre-uninstall script.
pub const RPMTRANS_FLAG_NOPREUNTRANS: c_int = 1 << 11;
/// Skip post-uninstall script.
pub const RPMTRANS_FLAG_NOPOSTUNTRANS: c_int = 1 << 12;

// ============================================================================
// Transaction Element Types
// ============================================================================

/// Transaction element: added.
pub const TR_ADDED: c_int = 1;
/// Transaction element: removed.
pub const TR_REMOVED: c_int = 2;
/// Transaction element: in RPMDB.
pub const TR_RPMDB: c_int = 3;

// ============================================================================
// RPMRC Return Codes
// ============================================================================

/// Operation successful.
pub const RPMRC_OK: c_int = 0;
/// Package not found.
pub const RPMRC_NOTFOUND: c_int = 1;
/// Operation failed.
pub const RPMRC_FAIL: c_int = 2;
/// Package not trusted.
pub const RPMRC_NOTTRUSTED: c_int = 3;
/// Missing key.
pub const RPMRC_NOKEY: c_int = 4;

// ============================================================================
// Verbosity Levels
// ============================================================================

/// Emergency level.
pub const RPMLOG_EMERG: c_int = 0;
/// Alert level.
pub const RPMLOG_ALERT: c_int = 1;
/// Critical level.
pub const RPMLOG_CRIT: c_int = 2;
/// Error level.
pub const RPMLOG_ERR: c_int = 3;
/// Warning level.
pub const RPMLOG_WARNING: c_int = 4;
/// Notice level.
pub const RPMLOG_NOTICE: c_int = 5;
/// Info level.
pub const RPMLOG_INFO: c_int = 6;
/// Debug level.
pub const RPMLOG_DEBUG: c_int = 7;

#[link(name = "rpm")]
extern "C" {
    // Initialization
    /// Read RPM configuration files.
    pub fn rpmReadConfigFiles(file: *const c_char, target: *const c_char) -> c_int;
    /// Free RPM configuration strings.
    pub fn rpmFreeRpmrcStrings();
    /// Free crypto state.
    pub fn rpmFreeCrypto();

    // Transaction set
    /// Create a new transaction set.
    pub fn rpmtsCreate() -> rpmts;
    /// Free a transaction set.
    pub fn rpmtsFree(ts: rpmts) -> rpmts;
    /// Open the RPM database.
    pub fn rpmtsOpenDB(ts: rpmts, mode: c_int) -> c_int;
    /// Close the RPM database.
    pub fn rpmtsCloseDB(ts: rpmts) -> c_int;
    /// Initialize the RPM database.
    pub fn rpmtsInitDB(ts: rpmts, perms: c_int) -> c_int;
    /// Get the database path.
    pub fn rpmtsGetDBPath(ts: rpmts) -> *const c_char;
    /// Set the root directory.
    pub fn rpmtsSetRootDir(ts: rpmts, root_dir: *const c_char) -> c_int;
    /// Get the root directory.
    pub fn rpmtsGetRootDir(ts: rpmts) -> *const c_char;
    /// Set transaction flags.
    pub fn rpmtsSetFlags(ts: rpmts, flags: c_int) -> c_int;
    /// Get transaction flags.
    pub fn rpmtsGetFlags(ts: rpmts) -> c_int;

    // Database
    /// Get the database from a transaction set.
    pub fn rpmtsGetRdb(ts: rpmts) -> rpmdb;
    /// Open the database.
    pub fn rpmdbOpen(ts: rpmts, dbp: *mut rpmdb, mode: c_int, perms: c_int) -> c_int;
    /// Close the database.
    pub fn rpmdbClose(db: rpmdb);
    /// Create a database iterator.
    pub fn rpmdbGetIterator(
        db: rpmdb,
        rpmtag: c_int,
        key: *const c_void,
        keylen: usize,
    ) -> rpmdbMatchIterator;
    /// Get iterator count.
    pub fn rpmdbGetIteratorCount(di: rpmdbMatchIterator) -> usize;
    /// Get next header from iterator.
    pub fn rpmdbNextIterator(di: rpmdbMatchIterator) -> Header;
    /// Free database iterator.
    pub fn rpmdbFreeIterator(di: rpmdbMatchIterator) -> rpmdbMatchIterator;
    /// Count packages with given name.
    pub fn rpmdbCountPackages(db: rpmdb, name: *const c_char) -> c_int;

    // Header operations
    /// Free a header.
    pub fn headerFree(h: Header) -> Header;
    /// Link (increment refcount) a header.
    pub fn headerLink(h: Header) -> Header;
    /// Get header data.
    pub fn headerGet(h: Header, tag: c_int, td: *mut c_void, flags: c_int) -> c_int;
    /// Get header string.
    pub fn headerGetString(h: Header, tag: c_int) -> *const c_char;
    /// Get header number.
    pub fn headerGetNumber(h: Header, tag: c_int) -> u64;
    /// Format header as string.
    pub fn headerFormat(h: Header, fmt: *const c_char, errmsg: *mut *mut c_char) -> *mut c_char;
    /// Check if header has entry.
    pub fn headerIsEntry(h: Header, tag: c_int) -> c_int;

    // Transaction operations
    /// Add install element to transaction.
    pub fn rpmtsAddInstallElement(
        ts: rpmts,
        h: Header,
        key: *mut c_void,
        update: c_int,
        relocs: *mut c_void,
    ) -> c_int;
    /// Add erase element to transaction.
    pub fn rpmtsAddEraseElement(ts: rpmts, h: Header, dboffset: c_int) -> c_int;
    /// Check transaction.
    pub fn rpmtsCheck(ts: rpmts) -> c_int;
    /// Order transaction.
    pub fn rpmtsOrder(ts: rpmts) -> c_int;
    /// Run transaction.
    pub fn rpmtsRun(ts: rpmts, ok_probs: *mut c_void, ignore_set: c_int) -> c_int;
    /// Clean transaction.
    pub fn rpmtsClean(ts: rpmts);
    /// Empty transaction.
    pub fn rpmtsEmpty(ts: rpmts);

    // Transaction elements
    /// Get number of elements in transaction.
    pub fn rpmtsNElements(ts: rpmts) -> c_int;
    /// Get transaction element by index.
    pub fn rpmtsElement(ts: rpmts, index: c_int) -> rpmte;
    /// Get transaction element type.
    pub fn rpmteType(te: rpmte) -> c_int;
    /// Get transaction element name.
    pub fn rpmteN(te: rpmte) -> *const c_char;
    /// Get transaction element epoch.
    pub fn rpmteE(te: rpmte) -> *const c_char;
    /// Get transaction element version.
    pub fn rpmteV(te: rpmte) -> *const c_char;
    /// Get transaction element release.
    pub fn rpmteR(te: rpmte) -> *const c_char;
    /// Get transaction element architecture.
    pub fn rpmteA(te: rpmte) -> *const c_char;
    /// Get transaction element operating system.
    pub fn rpmteO(te: rpmte) -> *const c_char;
    /// Get transaction element NEVR.
    pub fn rpmteNEVR(te: rpmte) -> *const c_char;
    /// Get transaction element NEVRA.
    pub fn rpmteNEVRA(te: rpmte) -> *const c_char;
    /// Get transaction element file size.
    pub fn rpmtePkgFileSize(te: rpmte) -> u64;

    // Dependency sets
    /// Free dependency set.
    pub fn rpmdsFree(ds: rpmds) -> rpmds;
    /// Initialize dependency set.
    pub fn rpmdsInit(ds: rpmds) -> rpmds;
    /// Get next dependency.
    pub fn rpmdsNext(ds: rpmds) -> c_int;
    /// Get dependency name.
    pub fn rpmdsN(ds: rpmds) -> *const c_char;
    /// Get dependency epoch.
    pub fn rpmdsE(ds: rpmds) -> *const c_char;
    /// Get dependency version.
    pub fn rpmdsV(ds: rpmds) -> *const c_char;
    /// Get dependency flags.
    pub fn rpmdsFlags(ds: rpmds) -> c_int;

    // Version comparison
    /// Compare two version strings.
    pub fn rpmverCmp(v1: *const c_char, v2: *const c_char) -> c_int;

    // String functions
    /// Expand RPM macro.
    pub fn rpmExpand(arg: *const c_char, ...) -> *mut c_char;
    /// Free RPM string.
    pub fn rpmFreeString(str: *mut c_char);

    // Logging
    /// Set verbosity level.
    pub fn rpmSetVerbosity(level: c_int);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants() {
        assert_eq!(RPMTAG_NAME, 1000);
        assert_eq!(RPMTAG_VERSION, 1001);
        assert_eq!(RPMTAG_RELEASE, 1002);
        assert_eq!(RPMTRANS_FLAG_NONE, 0);
        assert_eq!(RPMRC_OK, 0);
        assert_eq!(TR_ADDED, 1);
    }
}

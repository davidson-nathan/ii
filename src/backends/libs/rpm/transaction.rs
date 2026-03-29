//! Safe wrapper for RPM transaction set.

use std::ffi::{CStr, CString};
use std::fmt;
use std::marker::PhantomData;

use super::sys::*;
use super::{Database, Error, Result};

fn cstring(value: &str, context: &str) -> Result<CString> {
    CString::new(value).map_err(|_| Error::invalid_cstring(context))
}

fn zero_is_ok(rc: i32, context: &str) -> Result<()> {
    if rc == 0 {
        Ok(())
    } else {
        Err(Error::TransactionFailed(format!(
            "{} failed with code {}",
            context, rc
        )))
    }
}

fn cstr_or_empty(ptr: *const std::ffi::c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        // SAFETY: The pointer comes from librpm and is either null or NUL-terminated.
        unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() }
    }
}

/// Transaction flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransactionFlags {
    bits: i32,
}

impl TransactionFlags {
    /// No flags.
    pub const NONE: Self = TransactionFlags {
        bits: RPMTRANS_FLAG_NONE,
    };
    /// Test mode (don't actually install).
    pub const TEST: Self = TransactionFlags {
        bits: RPMTRANS_FLAG_TEST,
    };
    /// Don't run scripts.
    pub const NOSCRIPTS: Self = TransactionFlags {
        bits: RPMTRANS_FLAG_NOSCRIPTS,
    };
    /// Don't run triggers.
    pub const NOTRIGGERS: Self = TransactionFlags {
        bits: RPMTRANS_FLAG_NOTRIGGERS,
    };
    /// Don't install docs.
    pub const NODOCS: Self = TransactionFlags {
        bits: RPMTRANS_FLAG_NODOCS,
    };
    /// Install all files.
    pub const ALLFILES: Self = TransactionFlags {
        bits: RPMTRANS_FLAG_ALLFILES,
    };
    /// Keep obsolete packages.
    pub const KEEPOBSOLETE: Self = TransactionFlags {
        bits: RPMTRANS_FLAG_KEEPOBSOLETE,
    };

    /// Combine two flags.
    pub fn union(self, other: Self) -> Self {
        TransactionFlags {
            bits: self.bits | other.bits,
        }
    }

    /// Get the raw bits.
    pub fn bits(self) -> i32 {
        self.bits
    }
}

impl Default for TransactionFlags {
    fn default() -> Self {
        Self::NONE
    }
}

impl fmt::Display for TransactionFlags {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.bits)
    }
}

/// Transaction element type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionElementType {
    /// Package being added.
    Added,
    /// Package being removed.
    Removed,
    /// Package already in RPMDB.
    RpmDb,
    /// Unknown type.
    Unknown,
}

impl TransactionElementType {
    /// Create from C integer.
    pub fn from_int(value: i32) -> Self {
        match value {
            TR_ADDED => TransactionElementType::Added,
            TR_REMOVED => TransactionElementType::Removed,
            TR_RPMDB => TransactionElementType::RpmDb,
            _ => TransactionElementType::Unknown,
        }
    }
}

/// Transaction element (a package in the transaction).
pub struct TransactionElement<'ts> {
    te: rpmte,
    _marker: PhantomData<&'ts TransactionSet>,
}

impl TransactionElement<'_> {
    /// Get the element type.
    pub fn element_type(&self) -> TransactionElementType {
        // SAFETY: `te` is provided by librpm and valid while the transaction is alive.
        unsafe { TransactionElementType::from_int(rpmteType(self.te)) }
    }

    /// Get the package name.
    pub fn name(&self) -> String {
        // SAFETY: `te` is valid, librpm returns null or a valid C string.
        unsafe { cstr_or_empty(rpmteN(self.te)) }
    }

    /// Get the package epoch.
    pub fn epoch(&self) -> String {
        // SAFETY: `te` is valid, librpm returns null or a valid C string.
        unsafe { cstr_or_empty(rpmteE(self.te)) }
    }

    /// Get the package version.
    pub fn version(&self) -> String {
        // SAFETY: `te` is valid, librpm returns null or a valid C string.
        unsafe { cstr_or_empty(rpmteV(self.te)) }
    }

    /// Get the package release.
    pub fn release(&self) -> String {
        // SAFETY: `te` is valid, librpm returns null or a valid C string.
        unsafe { cstr_or_empty(rpmteR(self.te)) }
    }

    /// Get the package architecture.
    pub fn arch(&self) -> String {
        // SAFETY: `te` is valid, librpm returns null or a valid C string.
        unsafe { cstr_or_empty(rpmteA(self.te)) }
    }

    /// Get the package OS.
    pub fn os(&self) -> String {
        // SAFETY: `te` is valid, librpm returns null or a valid C string.
        unsafe { cstr_or_empty(rpmteO(self.te)) }
    }

    /// Get the full NEVR (Name-Epoch-Version-Release).
    pub fn nevr(&self) -> String {
        // SAFETY: `te` is valid, librpm returns null or a valid C string.
        unsafe { cstr_or_empty(rpmteNEVR(self.te)) }
    }

    /// Get the full NEVRA (Name-Epoch-Version-Release-Architecture).
    pub fn nevra(&self) -> String {
        // SAFETY: `te` is valid, librpm returns null or a valid C string.
        unsafe { cstr_or_empty(rpmteNEVRA(self.te)) }
    }

    /// Get the package file size.
    pub fn file_size(&self) -> u64 {
        // SAFETY: `te` is valid while borrowed from the transaction set.
        unsafe { rpmtePkgFileSize(self.te) }
    }
}

/// Safe wrapper for an RPM transaction set.
pub struct TransactionSet {
    ts: rpmts,
}

impl TransactionSet {
    /// Create a new transaction set.
    pub fn new() -> Result<Self> {
        // SAFETY: FFI call with no preconditions.
        let ts = unsafe { rpmtsCreate() };
        if ts.is_null() {
            return Err(Error::InitFailed(
                "failed to create transaction set".to_string(),
            ));
        }

        Ok(TransactionSet { ts })
    }

    /// Initialize the RPM library.
    pub fn init() -> Result<()> {
        // SAFETY: Passing nulls asks librpm to load default config.
        let rc = unsafe { rpmReadConfigFiles(std::ptr::null(), std::ptr::null()) };
        super::error::rpmrc_to_error(rc, "rpmReadConfigFiles")
    }

    /// Open the RPM database.
    pub fn open_database(&self) -> Result<()> {
        // `mode` is the open mode; `0` means readonly default.
        // SAFETY: `self.ts` is a valid transaction handle.
        let rc = unsafe { rpmtsOpenDB(self.ts, 0) };
        zero_is_ok(rc, "rpmtsOpenDB")
    }

    /// Initialize the RPM database.
    pub fn init_database(&self) -> Result<()> {
        // SAFETY: `self.ts` is a valid transaction handle.
        let rc = unsafe { rpmtsInitDB(self.ts, 0o644) };
        zero_is_ok(rc, "rpmtsInitDB")
    }

    /// Close the RPM database.
    pub fn close_database(&self) -> Result<()> {
        // SAFETY: `self.ts` is a valid transaction handle.
        let rc = unsafe { rpmtsCloseDB(self.ts) };
        zero_is_ok(rc, "rpmtsCloseDB")
    }

    /// Get the database path.
    pub fn db_path(&self) -> Option<String> {
        // SAFETY: `self.ts` is valid, return can be null.
        let ptr = unsafe { rpmtsGetDBPath(self.ts) };
        if ptr.is_null() {
            None
        } else {
            // SAFETY: Non-null value from librpm is a valid C string.
            Some(unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() })
        }
    }

    /// Set the root directory.
    pub fn set_root_dir(&self, root: &str) -> Result<()> {
        let root_cstr = cstring(root, "root directory")?;
        // SAFETY: `self.ts` is valid and `root_cstr` is NUL-terminated.
        let rc = unsafe { rpmtsSetRootDir(self.ts, root_cstr.as_ptr()) };
        zero_is_ok(rc, "rpmtsSetRootDir")
    }

    /// Get the root directory.
    pub fn root_dir(&self) -> Option<String> {
        // SAFETY: `self.ts` is valid, return can be null.
        let ptr = unsafe { rpmtsGetRootDir(self.ts) };
        if ptr.is_null() {
            None
        } else {
            // SAFETY: Non-null value from librpm is a valid C string.
            Some(unsafe { CStr::from_ptr(ptr).to_string_lossy().into_owned() })
        }
    }

    /// Set transaction flags.
    pub fn set_flags(&self, flags: TransactionFlags) {
        // SAFETY: `self.ts` is valid.
        unsafe {
            rpmtsSetFlags(self.ts, flags.bits());
        }
    }

    /// Get transaction flags.
    pub fn flags(&self) -> TransactionFlags {
        // SAFETY: `self.ts` is valid.
        let bits = unsafe { rpmtsGetFlags(self.ts) };
        TransactionFlags { bits }
    }

    /// Validate transaction dependencies.
    pub fn check(&self) -> Result<()> {
        // SAFETY: `self.ts` is valid.
        let rc = unsafe { rpmtsCheck(self.ts) };
        zero_is_ok(rc, "rpmtsCheck")
    }

    /// Order transaction elements for execution.
    pub fn order(&self) -> Result<()> {
        // SAFETY: `self.ts` is valid.
        let rc = unsafe { rpmtsOrder(self.ts) };
        zero_is_ok(rc, "rpmtsOrder")
    }

    /// Execute the transaction.
    pub fn run(&self, ignore_set: i32) -> Result<()> {
        // SAFETY: `self.ts` is valid, null `ok_probs` means default behavior.
        let rc = unsafe { rpmtsRun(self.ts, std::ptr::null_mut(), ignore_set) };
        zero_is_ok(rc, "rpmtsRun")
    }

    /// Clean temporary transaction state.
    pub fn clean(&self) {
        // SAFETY: `self.ts` is valid.
        unsafe {
            rpmtsClean(self.ts);
        }
    }

    /// Remove all elements from the current transaction.
    pub fn clear(&self) {
        // SAFETY: `self.ts` is valid.
        unsafe {
            rpmtsEmpty(self.ts);
        }
    }

    /// Get the database wrapper.
    pub fn database(&self) -> Result<Database<'_>> {
        Database::new(self.ts)
    }

    /// Get the number of elements in the transaction.
    pub fn num_elements(&self) -> i32 {
        // SAFETY: `self.ts` is valid.
        unsafe { rpmtsNElements(self.ts) }
    }

    /// Get a transaction element by index.
    pub fn element(&self, index: i32) -> Option<TransactionElement<'_>> {
        // SAFETY: `self.ts` is valid.
        let te = unsafe { rpmtsElement(self.ts, index) };
        if te.is_null() {
            None
        } else {
            Some(TransactionElement {
                te,
                _marker: PhantomData,
            })
        }
    }

    /// Iterate over transaction elements.
    pub fn iter_elements(&self) -> TransactionElementIter<'_> {
        TransactionElementIter {
            ts: self,
            index: 0,
            count: self.num_elements(),
        }
    }
}

impl Drop for TransactionSet {
    fn drop(&mut self) {
        if self.ts.is_null() {
            return;
        }

        // Best-effort close if a DB was opened.
        // SAFETY: `self.ts` is valid until `rpmtsFree` returns.
        unsafe {
            let _ = rpmtsCloseDB(self.ts);
            let _ = rpmtsFree(self.ts);
        }
    }
}

/// Iterator over transaction elements.
pub struct TransactionElementIter<'a> {
    ts: &'a TransactionSet,
    index: i32,
    count: i32,
}

impl<'a> Iterator for TransactionElementIter<'a> {
    type Item = TransactionElement<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.count {
            None
        } else {
            let item = self.ts.element(self.index);
            self.index += 1;
            item
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transaction_flags() {
        let flags = TransactionFlags::NONE;
        assert_eq!(flags.bits(), 0);

        let flags = TransactionFlags::TEST.union(TransactionFlags::NOSCRIPTS);
        assert_ne!(flags.bits(), 0);
    }

    #[test]
    fn test_transaction_element_type() {
        assert_eq!(
            TransactionElementType::from_int(TR_ADDED),
            TransactionElementType::Added
        );
        assert_eq!(
            TransactionElementType::from_int(TR_REMOVED),
            TransactionElementType::Removed
        );
        assert_eq!(
            TransactionElementType::from_int(TR_RPMDB),
            TransactionElementType::RpmDb
        );
    }

    #[test]
    fn test_cstring_rejects_nul() {
        assert!(cstring("rpm\0pkg", "package name").is_err());
    }
}

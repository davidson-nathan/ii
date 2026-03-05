//! Transaction support for ALPM

use super::error::Error as AlpmError;
use super::error::Result;
use super::sys;
use super::Handle;

bitflags::bitflags! {
    /// Transaction flags
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TransactionFlags: i32 {
        /// Ignore dependency checks
        const NO_DEPS = sys::ALPM_TRANS_FLAG_NODEPS;
        /// Ignore version dependencies
        const NO_DEPS_VERSION = sys::ALPM_TRANS_FLAG_NODEPS_VERSION;
        /// Ignore conflicts
        const NO_CONFLICTS = sys::ALPM_TRANS_FLAG_NOCONFLICTS;
        /// Don't run scriptlets
        const NO_SCRIPTLET = sys::ALPM_TRANS_FLAG_NOSCRIPTLET;
        /// Don't run hooks
        const NO_HOOK = sys::ALPM_TRANS_FLAG_NOHOOK;
        /// Only upgrade if needed
        const NEEDED = sys::ALPM_TRANS_FLAG_NEEDED;
        /// Mark all packages as explicit
        const ALL_EXPLICIT = sys::ALPM_TRANS_FLAG_ALLEXPLICIT;
        /// Remove unneeded dependencies
        const UNNEEDED = sys::ALPM_TRANS_FLAG_UNNEEDED;
        /// Remove dependencies recursively
        const RECURSE = sys::ALPM_TRANS_FLAG_RECURSE;
        /// Remove all dependencies recursively
        const RECURSE_ALL = sys::ALPM_TRANS_FLAG_RECURSEALL;
        /// Cascade package removal
        const CASCADE = sys::ALPM_TRANS_FLAG_CASCADE;
        /// Download only
        const DOWNLOAD_ONLY = sys::ALPM_TRANS_FLAG_DOWNLOADONLY;
        /// Don't save configuration files
        const NO_SAVE = sys::ALPM_TRANS_FLAG_NOSAVE;
    }
}

impl Default for TransactionFlags {
    fn default() -> Self {
        TransactionFlags::empty()
    }
}

/// Transaction state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionState {
    /// No transaction active
    None,
    /// Transaction initialized
    Initialized,
    /// Transaction prepared
    Prepared,
    /// Transaction committed
    Committed,
    /// Transaction interrupted
    Interrupted,
}

/// RAII wrapper for ALPM transaction
///
/// Automatically releases the transaction when dropped.
pub struct Transaction<'a> {
    handle: &'a Handle,
    state: TransactionState,
}

impl<'a> Transaction<'a> {
    /// Start a new transaction
    pub fn new(handle: &'a Handle, flags: TransactionFlags) -> Result<Self> {
        handle.trans_init(flags)?;
        Ok(Self {
            handle,
            state: TransactionState::Initialized,
        })
    }

    /// Prepare the transaction
    pub fn prepare(&mut self) -> Result<()> {
        if self.state != TransactionState::Initialized {
            return Err(AlpmError::TransNotPrepared);
        }

        self.handle.trans_prepare()?;
        self.state = TransactionState::Prepared;
        Ok(())
    }

    /// Commit the transaction
    pub fn commit(&mut self) -> Result<()> {
        if self.state != TransactionState::Prepared {
            return Err(AlpmError::TransNotPrepared);
        }

        self.handle.trans_commit()?;
        self.state = TransactionState::Committed;
        Ok(())
    }

    /// Interrupt the transaction
    pub fn interrupt(&self) -> Result<()> {
        // SAFETY: handle.ptr is valid
        let ret = unsafe { sys::alpm_trans_interrupt(self.handle.as_ptr()) };

        if ret != 0 {
            return Err(self.handle.last_error());
        }

        Ok(())
    }

    /// Get current state
    pub fn state(&self) -> TransactionState {
        self.state
    }
}

impl<'a> Drop for Transaction<'a> {
    fn drop(&mut self) {
        if self.state != TransactionState::Committed {
            // Release the transaction if not committed
            let _ = self.handle.trans_release();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test TransactionFlags default is empty
    #[test]
    fn test_transaction_flags_default() {
        let flags = TransactionFlags::default();
        assert!(flags.is_empty());
    }

    /// Test TransactionFlags can be combined using known working flags
    #[test]
    fn test_transaction_flags_combine() {
        // Use flags that are confirmed to exist
        let flags = TransactionFlags::NO_DEPS | TransactionFlags::NEEDED;
        assert!(flags.contains(TransactionFlags::NO_DEPS));
        assert!(flags.contains(TransactionFlags::NEEDED));
    }

    /// Test TransactionFlags contains()
    #[test]
    fn test_transaction_flags_contains() {
        let flags = TransactionFlags::NO_SCRIPTLET | TransactionFlags::CASCADE;
        assert!(flags.contains(TransactionFlags::NO_SCRIPTLET));
        assert!(flags.contains(TransactionFlags::CASCADE));
        assert!(!flags.contains(TransactionFlags::NO_DEPS));
    }

    /// Test TransactionFlags bits match expected values
    #[test]
    fn test_transaction_flags_bits() {
        let flags = TransactionFlags::NO_DEPS;
        assert_eq!(flags.bits(), 1); // ALPM_TRANS_FLAG_NODEPS = 1 << 0
    }

    /// Test TransactionState enum variants
    #[test]
    fn test_transaction_state_variants() {
        let _ = TransactionState::None;
        let _ = TransactionState::Initialized;
        let _ = TransactionState::Prepared;
        let _ = TransactionState::Committed;
        let _ = TransactionState::Interrupted;
    }

    /// Test TransactionState debug format
    #[test]
    fn test_transaction_state_debug() {
        let state = TransactionState::Prepared;
        let debug_str = format!("{:?}", state);
        assert!(debug_str.contains("Prepared"));
    }
}

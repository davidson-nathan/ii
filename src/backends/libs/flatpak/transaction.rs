//! Safe wrapper for FlatpakTransaction

use super::glib::GObjectPtr;
use super::sys::*;
use super::{Error, Installation, Result};

/// Transaction operation type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionOperation {
    /// Install operation
    Install,
    /// Update operation
    Update,
    /// Install bundle operation
    InstallBundle,
    /// Uninstall operation
    Uninstall,
    /// Update local operation
    UpdateLocal,
}

impl TransactionOperation {
    /// Convert from C integer
    pub fn from_int(value: i32) -> Option<Self> {
        match value {
            FLATPAK_TRANSACTION_OPERATION_INSTALL => Some(TransactionOperation::Install),
            FLATPAK_TRANSACTION_OPERATION_UPDATE => Some(TransactionOperation::Update),
            FLATPAK_TRANSACTION_OPERATION_INSTALL_BUNDLE => {
                Some(TransactionOperation::InstallBundle)
            }
            FLATPAK_TRANSACTION_OPERATION_UNINSTALL => Some(TransactionOperation::Uninstall),
            FLATPAK_TRANSACTION_OPERATION_UPDATE_LOCAL => Some(TransactionOperation::UpdateLocal),
            _ => None,
        }
    }

    /// Convert to C integer
    pub fn to_int(self) -> i32 {
        match self {
            TransactionOperation::Install => FLATPAK_TRANSACTION_OPERATION_INSTALL,
            TransactionOperation::Update => FLATPAK_TRANSACTION_OPERATION_UPDATE,
            TransactionOperation::InstallBundle => FLATPAK_TRANSACTION_OPERATION_INSTALL_BUNDLE,
            TransactionOperation::Uninstall => FLATPAK_TRANSACTION_OPERATION_UNINSTALL,
            TransactionOperation::UpdateLocal => FLATPAK_TRANSACTION_OPERATION_UPDATE_LOCAL,
        }
    }
}

/// Transaction result
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionResult {
    /// No change
    NoChange,
    /// Success
    Success,
    /// Skip
    Skip,
}

impl TransactionResult {
    /// Convert from C integer
    pub fn from_int(value: i32) -> Option<Self> {
        match value {
            FLATPAK_TRANSACTION_RESULT_NO_CHANGE => Some(TransactionResult::NoChange),
            FLATPAK_TRANSACTION_RESULT_SUCCESS => Some(TransactionResult::Success),
            FLATPAK_TRANSACTION_RESULT_SKIP => Some(TransactionResult::Skip),
            _ => None,
        }
    }

    /// Convert to C integer
    pub fn to_int(self) -> i32 {
        match self {
            TransactionResult::NoChange => FLATPAK_TRANSACTION_RESULT_NO_CHANGE,
            TransactionResult::Success => FLATPAK_TRANSACTION_RESULT_SUCCESS,
            TransactionResult::Skip => FLATPAK_TRANSACTION_RESULT_SKIP,
        }
    }
}

/// Safe wrapper for FlatpakTransaction
pub struct Transaction {
    inner: GObjectPtr,
}

impl Transaction {
    /// Create a new transaction for the given installation
    pub fn new(installation: &Installation) -> Result<Self> {
        unsafe {
            let mut error = std::ptr::null_mut();
            let ptr = flatpak_transaction_new_for_installation(
                installation.as_ptr(),
                std::ptr::null_mut(),
                &mut error,
            );

            if ptr.is_null() {
                if !error.is_null() {
                    let err = super::error::gerror_to_error(error);
                    g_error_free(error);
                    return Err(err);
                }
                return Err(Error::TransactionFailed(
                    "Failed to create transaction".to_string(),
                ));
            }

            Ok(Transaction {
                inner: GObjectPtr::from_raw(ptr as *mut GObject),
            })
        }
    }

    /// Add an install operation to the transaction
    pub fn add_install(&self, remote: &str, ref_: &str) -> Result<()> {
        unsafe {
            let mut error = std::ptr::null_mut();
            let remote_cstr = std::ffi::CString::new(remote).unwrap();
            let ref_cstr = std::ffi::CString::new(ref_).unwrap();

            let success = flatpak_transaction_add_install(
                self.as_ptr(),
                remote_cstr.as_ptr(),
                ref_cstr.as_ptr(),
                std::ptr::null_mut(),
                &mut error,
            );

            if !success {
                if !error.is_null() {
                    let err = super::error::gerror_to_error(error);
                    g_error_free(error);
                    return Err(err);
                }
                return Err(Error::TransactionFailed(format!(
                    "Failed to add install: {} from {}",
                    ref_, remote
                )));
            }

            Ok(())
        }
    }

    /// Add an update operation to the transaction
    pub fn add_update(&self, ref_: &str) -> Result<()> {
        unsafe {
            let mut error = std::ptr::null_mut();
            let ref_cstr = std::ffi::CString::new(ref_).unwrap();

            let success = flatpak_transaction_add_update(
                self.as_ptr(),
                ref_cstr.as_ptr(),
                std::ptr::null_mut(),
                std::ptr::null(),
                &mut error,
            );

            if !success {
                if !error.is_null() {
                    let err = super::error::gerror_to_error(error);
                    g_error_free(error);
                    return Err(err);
                }
                return Err(Error::TransactionFailed(format!(
                    "Failed to add update: {}",
                    ref_
                )));
            }

            Ok(())
        }
    }

    /// Add an uninstall operation to the transaction
    pub fn add_uninstall(&self, ref_: &str) -> Result<()> {
        unsafe {
            let mut error = std::ptr::null_mut();
            let ref_cstr = std::ffi::CString::new(ref_).unwrap();

            let success =
                flatpak_transaction_add_uninstall(self.as_ptr(), ref_cstr.as_ptr(), &mut error);

            if !success {
                if !error.is_null() {
                    let err = super::error::gerror_to_error(error);
                    g_error_free(error);
                    return Err(err);
                }
                return Err(Error::TransactionFailed(format!(
                    "Failed to add uninstall: {}",
                    ref_
                )));
            }

            Ok(())
        }
    }

    /// Run the transaction
    pub fn run(&self) -> Result<TransactionResult> {
        unsafe {
            let mut error = std::ptr::null_mut();
            let success = flatpak_transaction_run(self.as_ptr(), std::ptr::null_mut(), &mut error);

            if !success {
                if !error.is_null() {
                    let err = super::error::gerror_to_error(error);
                    g_error_free(error);
                    return Err(err);
                }
                return Err(Error::TransactionFailed("Transaction failed".to_string()));
            }

            // Assume success if we got here
            Ok(TransactionResult::Success)
        }
    }

    /// Abort the transaction
    pub fn abort(&self) {
        unsafe {
            flatpak_transaction_abort(self.as_ptr());
        }
    }

    /// Get the raw pointer
    fn as_ptr(&self) -> *mut FlatpakTransaction {
        self.inner.as_ptr() as *mut FlatpakTransaction
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transaction_operation_conversion() {
        assert_eq!(
            TransactionOperation::from_int(FLATPAK_TRANSACTION_OPERATION_INSTALL),
            Some(TransactionOperation::Install)
        );
        assert_eq!(
            TransactionOperation::from_int(FLATPAK_TRANSACTION_OPERATION_UPDATE),
            Some(TransactionOperation::Update)
        );
        assert_eq!(
            TransactionOperation::from_int(FLATPAK_TRANSACTION_OPERATION_UNINSTALL),
            Some(TransactionOperation::Uninstall)
        );
        assert_eq!(TransactionOperation::from_int(999), None);

        assert_eq!(
            TransactionOperation::Install.to_int(),
            FLATPAK_TRANSACTION_OPERATION_INSTALL
        );
        assert_eq!(
            TransactionOperation::Update.to_int(),
            FLATPAK_TRANSACTION_OPERATION_UPDATE
        );
    }

    #[test]
    fn test_transaction_result_conversion() {
        assert_eq!(
            TransactionResult::from_int(FLATPAK_TRANSACTION_RESULT_NO_CHANGE),
            Some(TransactionResult::NoChange)
        );
        assert_eq!(
            TransactionResult::from_int(FLATPAK_TRANSACTION_RESULT_SUCCESS),
            Some(TransactionResult::Success)
        );
        assert_eq!(
            TransactionResult::from_int(FLATPAK_TRANSACTION_RESULT_SKIP),
            Some(TransactionResult::Skip)
        );
        assert_eq!(TransactionResult::from_int(999), None);
    }
}

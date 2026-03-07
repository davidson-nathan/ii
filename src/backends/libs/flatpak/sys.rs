//! Raw FFI bindings for libflatpak
//!
//! This module contains unsafe raw bindings to the C library.
//! Do not use directly - use the safe wrappers instead.

#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::{c_char, c_int, c_void};

// ============================================================================
// GLib/GObject Types
// ============================================================================

/// GObject base type
#[repr(C)]
pub struct GObject {
    _private: [u8; 0],
}

/// GError structure
#[repr(C)]
pub struct GError {
    pub domain: u32,
    pub code: c_int,
    pub message: *mut c_char,
}

/// GCancellable
#[repr(C)]
pub struct GCancellable {
    _private: [u8; 0],
}

/// GAsyncResult
#[repr(C)]
pub struct GAsyncResult {
    _private: [u8; 0],
}

/// GAsyncReadyCallback
pub type GAsyncReadyCallback =
    Option<unsafe extern "C" fn(*mut GObject, *mut GAsyncResult, *mut c_void)>;

/// GDestroyNotify
pub type GDestroyNotify = Option<unsafe extern "C" fn(*mut c_void)>;

/// GList
#[repr(C)]
pub struct GList {
    pub data: *mut c_void,
    pub next: *mut GList,
    pub prev: *mut GList,
}

// ============================================================================
// Flatpak Types
// ============================================================================

/// FlatpakInstallation
#[repr(C)]
pub struct FlatpakInstallation {
    _private: [u8; 0],
}

/// FlatpakInstalledRef
#[repr(C)]
pub struct FlatpakInstalledRef {
    _private: [u8; 0],
}

/// FlatpakRemoteRef
#[repr(C)]
pub struct FlatpakRemoteRef {
    _private: [u8; 0],
}

/// FlatpakRemote
#[repr(C)]
pub struct FlatpakRemote {
    _private: [u8; 0],
}

/// FlatpakTransaction
#[repr(C)]
pub struct FlatpakTransaction {
    _private: [u8; 0],
}

/// FlatpakRef
#[repr(C)]
pub struct FlatpakRef {
    _private: [u8; 0],
}

/// FlatpakInstance
#[repr(C)]
pub struct FlatpakInstance {
    _private: [u8; 0],
}

/// FlatpakRelatedRef
#[repr(C)]
pub struct FlatpakRelatedRef {
    _private: [u8; 0],
}

// ============================================================================
// Enumerations
// ============================================================================

/// Reference kind
pub const FLATPAK_REF_KIND_APP: c_int = 0;
pub const FLATPAK_REF_KIND_RUNTIME: c_int = 1;

/// Installation kind
pub const FLATPAK_INSTALLATION_SYSTEM: c_int = 0;
pub const FLATPAK_INSTALLATION_USER: c_int = 1;

/// Remote type
pub const FLATPAK_REMOTE_TYPE_STATIC: c_int = 0;
pub const FLATPAK_REMOTE_TYPE_USB: c_int = 1;
pub const FLATPAK_REMOTE_TYPE_LAN: c_int = 2;

/// Transaction operation type
pub const FLATPAK_TRANSACTION_OPERATION_INSTALL: c_int = 0;
pub const FLATPAK_TRANSACTION_OPERATION_UPDATE: c_int = 1;
pub const FLATPAK_TRANSACTION_OPERATION_INSTALL_BUNDLE: c_int = 2;
pub const FLATPAK_TRANSACTION_OPERATION_UNINSTALL: c_int = 3;
pub const FLATPAK_TRANSACTION_OPERATION_UPDATE_LOCAL: c_int = 4;

/// Transaction result
pub const FLATPAK_TRANSACTION_RESULT_NO_CHANGE: c_int = 0;
pub const FLATPAK_TRANSACTION_RESULT_SUCCESS: c_int = 1;
pub const FLATPAK_TRANSACTION_RESULT_SKIP: c_int = 2;

// ============================================================================
// GLib Functions
// ============================================================================

extern "C" {
    pub fn g_object_ref(object: *mut GObject) -> *mut GObject;
    pub fn g_object_unref(object: *mut GObject);
    pub fn g_error_free(error: *mut GError);
    pub fn g_list_free(list: *mut GList);
    pub fn g_list_free_full(list: *mut GList, free_func: GDestroyNotify);
    pub fn g_list_length(list: *mut GList) -> u32;
    pub fn g_list_nth_data(list: *mut GList, n: u32) -> *mut c_void;
    pub fn g_cancellable_new() -> *mut GCancellable;
    pub fn g_cancellable_cancel(cancellable: *mut GCancellable);
    pub fn g_cancellable_is_cancelled(cancellable: *mut GCancellable) -> bool;
    pub fn g_object_ref_sink(object: *mut GObject) -> *mut GObject;
    pub fn g_strdup(str: *const c_char) -> *mut c_char;
    pub fn g_free(mem: *mut c_void);
}

// ============================================================================
// Flatpak Installation Functions
// ============================================================================

extern "C" {
    pub fn flatpak_installation_new_system(
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut FlatpakInstallation;

    pub fn flatpak_installation_new_user(
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut FlatpakInstallation;

    pub fn flatpak_installation_new_for_path(
        path: *mut c_void, // GFile
        user: bool,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut FlatpakInstallation;

    pub fn flatpak_installation_get_is_user(installation: *mut FlatpakInstallation) -> bool;

    pub fn flatpak_installation_get_path(installation: *mut FlatpakInstallation) -> *mut c_void; // GFile

    pub fn flatpak_installation_get_id(installation: *mut FlatpakInstallation) -> *const c_char;

    pub fn flatpak_installation_get_display_name(
        installation: *mut FlatpakInstallation,
    ) -> *const c_char;

    pub fn flatpak_installation_get_priority(installation: *mut FlatpakInstallation) -> c_int;

    pub fn flatpak_installation_list_installed_refs(
        installation: *mut FlatpakInstallation,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut GList;

    pub fn flatpak_installation_list_installed_refs_by_kind(
        installation: *mut FlatpakInstallation,
        kind: c_int,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut GList;

    pub fn flatpak_installation_get_installed_ref(
        installation: *mut FlatpakInstallation,
        kind: c_int,
        name: *const c_char,
        arch: *const c_char,
        branch: *const c_char,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut FlatpakInstalledRef;

    pub fn flatpak_installation_list_remotes(
        installation: *mut FlatpakInstallation,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut GList;

    pub fn flatpak_installation_get_remote_by_name(
        installation: *mut FlatpakInstallation,
        name: *const c_char,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut FlatpakRemote;

    pub fn flatpak_installation_update(
        installation: *mut FlatpakInstallation,
        flags: c_int,
        kind: c_int,
        name: *const c_char,
        arch: *const c_char,
        branch: *const c_char,
        progress: *mut c_void, // FlatpakProgressCallback
        progress_data: *mut c_void,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut FlatpakInstalledRef;

    pub fn flatpak_installation_update_full(
        installation: *mut FlatpakInstallation,
        flags: c_int,
        kind: c_int,
        name: *const c_char,
        arch: *const c_char,
        branch: *const c_char,
        subpaths: *mut *mut c_char,
        progress: *mut c_void,
        progress_data: *mut c_void,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut FlatpakInstalledRef;

    pub fn flatpak_installation_uninstall(
        installation: *mut FlatpakInstallation,
        kind: c_int,
        name: *const c_char,
        arch: *const c_char,
        branch: *const c_char,
        progress: *mut c_void,
        progress_data: *mut c_void,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> bool;
}

// ============================================================================
// Flatpak Ref Functions
// ============================================================================

extern "C" {
    pub fn flatpak_ref_get_name(ref_: *mut FlatpakRef) -> *const c_char;
    pub fn flatpak_ref_get_arch(ref_: *mut FlatpakRef) -> *const c_char;
    pub fn flatpak_ref_get_branch(ref_: *mut FlatpakRef) -> *const c_char;
    pub fn flatpak_ref_get_commit(ref_: *mut FlatpakRef) -> *const c_char;
    pub fn flatpak_ref_get_kind(ref_: *mut FlatpakRef) -> c_int;
    pub fn flatpak_ref_format_ref(ref_: *mut FlatpakRef) -> *mut c_char;
    pub fn flatpak_ref_parse(ref_: *const c_char, error: *mut *mut GError) -> *mut FlatpakRef;
}

// ============================================================================
// Flatpak Installed Ref Functions
// ============================================================================

extern "C" {
    pub fn flatpak_installed_ref_get_origin(ref_: *mut FlatpakInstalledRef) -> *const c_char;

    pub fn flatpak_installed_ref_get_latest_commit(ref_: *mut FlatpakInstalledRef)
        -> *const c_char;

    pub fn flatpak_installed_ref_get_installed_size(ref_: *mut FlatpakInstalledRef) -> u64;

    pub fn flatpak_installed_ref_get_is_current(ref_: *mut FlatpakInstalledRef) -> bool;

    pub fn flatpak_installed_ref_get_appdata_name(ref_: *mut FlatpakInstalledRef) -> *const c_char;

    pub fn flatpak_installed_ref_get_appdata_summary(
        ref_: *mut FlatpakInstalledRef,
    ) -> *const c_char;

    pub fn flatpak_installed_ref_get_appdata_version(
        ref_: *mut FlatpakInstalledRef,
    ) -> *const c_char;

    pub fn flatpak_installed_ref_get_appdata_license(
        ref_: *mut FlatpakInstalledRef,
    ) -> *const c_char;

    pub fn flatpak_installed_ref_load_appdata(
        ref_: *mut FlatpakInstalledRef,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut c_char;

    pub fn flatpak_installed_ref_load_metadata(
        ref_: *mut FlatpakInstalledRef,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut c_void; // GBytes
}

// ============================================================================
// Flatpak Remote Functions
// ============================================================================

extern "C" {
    pub fn flatpak_remote_get_name(remote: *mut FlatpakRemote) -> *const c_char;
    pub fn flatpak_remote_get_title(remote: *mut FlatpakRemote) -> *const c_char;
    pub fn flatpak_remote_get_url(remote: *mut FlatpakRemote) -> *const c_char;
    pub fn flatpak_remote_get_type_(remote: *mut FlatpakRemote) -> c_int;
    pub fn flatpak_remote_get_disabled(remote: *mut FlatpakRemote) -> bool;
    pub fn flatpak_remote_get_filter(remote: *mut FlatpakRemote) -> *const c_char;
    pub fn flatpak_remote_get_comment(remote: *mut FlatpakRemote) -> *const c_char;
    pub fn flatpak_remote_get_description(remote: *mut FlatpakRemote) -> *const c_char;
    pub fn flatpak_remote_get_homepage(remote: *mut FlatpakRemote) -> *const c_char;
    pub fn flatpak_remote_get_icon(remote: *mut FlatpakRemote) -> *const c_char;
    pub fn flatpak_remote_get_noenumerate(remote: *mut FlatpakRemote) -> bool;
    pub fn flatpak_remote_get_priority(remote: *mut FlatpakRemote) -> c_int;
}

// ============================================================================
// Flatpak Transaction Functions
// ============================================================================

extern "C" {
    pub fn flatpak_transaction_new_for_installation(
        installation: *mut FlatpakInstallation,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> *mut FlatpakTransaction;

    pub fn flatpak_transaction_add_install(
        transaction: *mut FlatpakTransaction,
        remote: *const c_char,
        ref_: *const c_char,
        subpaths: *mut *mut c_char,
        error: *mut *mut GError,
    ) -> bool;

    pub fn flatpak_transaction_add_update(
        transaction: *mut FlatpakTransaction,
        ref_: *const c_char,
        subpaths: *mut *mut c_char,
        commit: *const c_char,
        error: *mut *mut GError,
    ) -> bool;

    pub fn flatpak_transaction_add_uninstall(
        transaction: *mut FlatpakTransaction,
        ref_: *const c_char,
        error: *mut *mut GError,
    ) -> bool;

    pub fn flatpak_transaction_run(
        transaction: *mut FlatpakTransaction,
        cancellable: *mut GCancellable,
        error: *mut *mut GError,
    ) -> bool;

    pub fn flatpak_transaction_abort(transaction: *mut FlatpakTransaction);

    pub fn flatpak_transaction_get_operations(transaction: *mut FlatpakTransaction) -> *mut GList;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants() {
        assert_eq!(FLATPAK_REF_KIND_APP, 0);
        assert_eq!(FLATPAK_REF_KIND_RUNTIME, 1);
        assert_eq!(FLATPAK_INSTALLATION_SYSTEM, 0);
        assert_eq!(FLATPAK_INSTALLATION_USER, 1);
    }
}

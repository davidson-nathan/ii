//! Raw FFI bindings for libalpm
//!
//! This module contains unsafe raw bindings to the C library.
//! Do not use directly - use the safe wrappers instead.

#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::{c_char, c_int, c_void};

/// Opaque handle to ALPM
#[repr(C)]
pub struct alpm_handle_t {
    _private: [u8; 0],
}

/// Opaque handle to a package database
#[repr(C)]
pub struct alpm_db_t {
    _private: [u8; 0],
}

/// Opaque handle to a package
#[repr(C)]
pub struct alpm_pkg_t {
    _private: [u8; 0],
}

/// Opaque handle to a transaction
#[repr(C)]
pub struct alpm_trans_t {
    _private: [u8; 0],
}

/// Linked list (ALPM's internal list type)
#[repr(C)]
pub struct alpm_list_t {
    pub data: *mut c_void,
    pub prev: *mut alpm_list_t,
    pub next: *mut alpm_list_t,
}

/// Error codes from libalpm
#[repr(C)]
#[allow(non_camel_case_types)]
pub enum alpm_errno_t {
    ALPM_ERR_OK = 0,
    ALPM_ERR_MEMORY = 1,
    ALPM_ERR_SYSTEM = 2,
    ALPM_ERR_BADPERMS = 3,
    ALPM_ERR_NOT_A_FILE = 4,
    ALPM_ERR_NOT_A_DIR = 5,
    ALPM_ERR_WRONG_ARGS = 6,
    ALPM_ERR_DISK_SPACE = 7,
    ALPM_ERR_HANDLE = 8,
    ALPM_ERR_HANDLE_NULL = 9,
    ALPM_ERR_HANDLE_NOT_NULL = 10,
    ALPM_ERR_HANDLE_LOCK = 11,
    ALPM_ERR_DB_OPEN = 12,
    ALPM_ERR_DB_CREATE = 13,
    ALPM_ERR_DB_NULL = 14,
    ALPM_ERR_DB_NOT_NULL = 15,
    ALPM_ERR_DB_NOT_FOUND = 16,
    ALPM_ERR_DB_WRITE = 17,
    ALPM_ERR_DB_REMOVE = 18,
    ALPM_ERR_SERVER = 19,
    ALPM_ERR_PKG_NOT_FOUND = 20,
    ALPM_ERR_PKG_IGNORED = 21,
    ALPM_ERR_PKG_INVALID = 22,
    ALPM_ERR_PKG_OPEN = 23,
    ALPM_ERR_PKG_CANT_REMOVE = 24,
    ALPM_ERR_PKG_INVALID_NAME = 25,
    ALPM_ERR_PKG_INVALID_VERSION = 26,
    ALPM_ERR_PKG_REPO_NOT_FOUND = 27,
    ALPM_ERR_TRANS_NULL = 28,
    ALPM_ERR_TRANS_NOT_NULL = 29,
    ALPM_ERR_TRANS_PREP = 30,
    ALPM_ERR_TRANS_ABORT = 31,
    ALPM_ERR_TRANS_TYPE = 32,
    ALPM_ERR_TRANS_NOT_PREPARED = 33,
    ALPM_ERR_TRANS_PRUNE = 34,
    ALPM_ERR_TRANS_COMMIT = 35,
    ALPM_ERR_HOOK = 36,
}

/// Signature level flags
pub const ALPM_SIG_USE_DEFAULT: i32 = 0;
pub const ALPM_SIG_PACKAGE: i32 = 1 << 0;
pub const ALPM_SIG_PACKAGE_OPTIONAL: i32 = 1 << 1;
pub const ALPM_SIG_PACKAGE_MARGINAL_OK: i32 = 1 << 2;
pub const ALPM_SIG_PACKAGE_UNKNOWN_OK: i32 = 1 << 3;
pub const ALPM_SIG_DATABASE: i32 = 1 << 4;
pub const ALPM_SIG_DATABASE_OPTIONAL: i32 = 1 << 5;
pub const ALPM_SIG_DATABASE_MARGINAL_OK: i32 = 1 << 6;
pub const ALPM_SIG_DATABASE_UNKNOWN_OK: i32 = 1 << 7;

/// Transaction flags
pub const ALPM_TRANS_FLAG_NODEPS: i32 = 1 << 0;
pub const ALPM_TRANS_FLAG_NODEPS_VERSION: i32 = 1 << 1;
pub const ALPM_TRANS_FLAG_NOCONFLICTS: i32 = 1 << 2;
pub const ALPM_TRANS_FLAG_NOSCRIPTLET: i32 = 1 << 3;
pub const ALPM_TRANS_FLAG_NOHOOK: i32 = 1 << 4;
pub const ALPM_TRANS_FLAG_NEEDED: i32 = 1 << 5;
pub const ALPM_TRANS_FLAG_ALLEXPLICIT: i32 = 1 << 6;
pub const ALPM_TRANS_FLAG_UNNEEDED: i32 = 1 << 7;
pub const ALPM_TRANS_FLAG_RECURSE: i32 = 1 << 8;
pub const ALPM_TRANS_FLAG_RECURSEALL: i32 = 1 << 9;
pub const ALPM_TRANS_FLAG_CASCADE: i32 = 1 << 10;
pub const ALPM_TRANS_FLAG_DOWNLOADONLY: i32 = 1 << 11;
pub const ALPM_TRANS_FLAG_NOSAVE: i32 = 1 << 12;
pub const ALPM_TRANS_FLAG_ALLFLAGS: i32 = 0xFFFF;

extern "C" {
    // Handle functions
    pub fn alpm_initialize(
        root: *const c_char,
        dbpath: *const c_char,
        err: *mut alpm_errno_t,
    ) -> *mut alpm_handle_t;

    pub fn alpm_release(handle: *mut alpm_handle_t) -> c_int;

    pub fn alpm_errno(handle: *mut alpm_handle_t) -> alpm_errno_t;

    pub fn alpm_strerror(err: alpm_errno_t) -> *const c_char;

    pub fn alpm_get_localdb(handle: *mut alpm_handle_t) -> *mut alpm_db_t;

    pub fn alpm_register_syncdb(
        handle: *mut alpm_handle_t,
        treename: *const c_char,
        level: i32,
    ) -> *mut alpm_db_t;

    pub fn alpm_get_syncdbs(handle: *mut alpm_handle_t) -> *mut alpm_list_t;

    // Database functions
    pub fn alpm_db_get_name(db: *mut alpm_db_t) -> *const c_char;

    pub fn alpm_db_get_pkg(db: *mut alpm_db_t, name: *const c_char) -> *mut alpm_pkg_t;

    pub fn alpm_db_get_pkgcache(db: *mut alpm_db_t) -> *mut alpm_list_t;

    pub fn alpm_db_search(db: *mut alpm_db_t, needles: *mut alpm_list_t) -> *mut alpm_list_t;

    pub fn alpm_db_update(handle: *mut alpm_handle_t, dbs: *mut alpm_list_t, level: c_int)
        -> c_int;

    // Package functions
    pub fn alpm_pkg_get_name(pkg: *mut alpm_pkg_t) -> *const c_char;

    pub fn alpm_pkg_get_version(pkg: *mut alpm_pkg_t) -> *const c_char;

    pub fn alpm_pkg_get_desc(pkg: *mut alpm_pkg_t) -> *const c_char;

    pub fn alpm_pkg_get_url(pkg: *mut alpm_pkg_t) -> *const c_char;

    pub fn alpm_pkg_get_builddate(pkg: *mut alpm_pkg_t) -> i64;

    pub fn alpm_pkg_get_installdate(pkg: *mut alpm_pkg_t) -> i64;

    pub fn alpm_pkg_get_packager(pkg: *mut alpm_pkg_t) -> *const c_char;

    pub fn alpm_pkg_get_arch(pkg: *mut alpm_pkg_t) -> *const c_char;

    pub fn alpm_pkg_get_size(pkg: *mut alpm_pkg_t) -> i64;

    pub fn alpm_pkg_get_isize(pkg: *mut alpm_pkg_t) -> i64;

    pub fn alpm_pkg_get_db(pkg: *mut alpm_pkg_t) -> *mut alpm_db_t;

    pub fn alpm_pkg_get_filename(pkg: *mut alpm_pkg_t) -> *const c_char;

    pub fn alpm_pkg_get_md5sum(pkg: *mut alpm_pkg_t) -> *const c_char;

    pub fn alpm_pkg_get_sha256sum(pkg: *mut alpm_pkg_t) -> *const c_char;

    pub fn alpm_pkg_get_base64_sig(pkg: *mut alpm_pkg_t) -> *const c_char;

    pub fn alpm_pkg_get_licenses(pkg: *mut alpm_pkg_t) -> *mut alpm_list_t;

    pub fn alpm_pkg_get_groups(pkg: *mut alpm_pkg_t) -> *mut alpm_list_t;

    pub fn alpm_pkg_get_depends(pkg: *mut alpm_pkg_t) -> *mut alpm_list_t;

    pub fn alpm_pkg_get_optdepends(pkg: *mut alpm_pkg_t) -> *mut alpm_list_t;

    pub fn alpm_pkg_get_conflicts(pkg: *mut alpm_pkg_t) -> *mut alpm_list_t;

    pub fn alpm_pkg_get_provides(pkg: *mut alpm_pkg_t) -> *mut alpm_list_t;

    pub fn alpm_pkg_get_replaces(pkg: *mut alpm_pkg_t) -> *mut alpm_list_t;

    pub fn alpm_pkg_get_files(pkg: *mut alpm_pkg_t) -> *mut alpm_list_t;

    pub fn alpm_pkg_get_backup(pkg: *mut alpm_pkg_t) -> *mut alpm_list_t;

    pub fn alpm_pkg_get_reason(pkg: *mut alpm_pkg_t) -> c_int;

    // Transaction functions
    pub fn alpm_trans_init(handle: *mut alpm_handle_t, flags: i32) -> c_int;

    pub fn alpm_trans_prepare(handle: *mut alpm_handle_t, data: *mut *mut alpm_list_t) -> c_int;

    pub fn alpm_trans_commit(handle: *mut alpm_handle_t, data: *mut *mut alpm_list_t) -> c_int;

    pub fn alpm_trans_interrupt(handle: *mut alpm_handle_t) -> c_int;

    pub fn alpm_trans_release(handle: *mut alpm_handle_t) -> c_int;

    pub fn alpm_add_pkg(handle: *mut alpm_handle_t, pkg: *mut alpm_pkg_t) -> c_int;

    pub fn alpm_remove_pkg(handle: *mut alpm_handle_t, pkg: *mut alpm_pkg_t) -> c_int;

    // List functions
    pub fn alpm_list_first(list: *const alpm_list_t) -> *mut alpm_list_t;

    pub fn alpm_list_next(list: *const alpm_list_t) -> *mut alpm_list_t;

    pub fn alpm_list_getdata(list: *const alpm_list_t) -> *mut c_void;

    pub fn alpm_list_free(list: *mut alpm_list_t);

    pub fn alpm_list_free_inner(
        list: *mut alpm_list_t,
        free_fn: Option<unsafe extern "C" fn(*mut c_void)>,
    );

    pub fn alpm_list_count(list: *const alpm_list_t) -> usize;

    // String functions
    pub fn alpm_pkg_compute_requiredby(pkg: *mut alpm_pkg_t) -> *mut alpm_list_t;

    pub fn alpm_pkg_compute_optionalfor(pkg: *mut alpm_pkg_t) -> *mut alpm_list_t;

    // Version comparison
    pub fn alpm_pkg_vercmp(a: *const c_char, b: *const c_char) -> c_int;

    // Find packages
    pub fn alpm_find_satisfier(list: *mut alpm_list_t, dep: *const c_char) -> *mut alpm_pkg_t;

    pub fn alpm_find_group_pkgs(dbs: *mut alpm_list_t, name: *const c_char) -> *mut alpm_list_t;
}

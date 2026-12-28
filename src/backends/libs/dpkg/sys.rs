//! Raw FFI bindings for libdpkg
//!
//! This module contains unsafe raw bindings to the C library.
//! Do not use directly - use the safe wrappers instead.

#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::{c_char, c_int, c_void};

/// Layout of libdpkg's struct dpkg_version.
#[repr(C)]
#[allow(non_camel_case_types)]
pub struct dpkg_version {
    pub epoch: u32,
    pub version: *const c_char,
    pub revision: *const c_char,
}

/// Package want/action values
#[repr(C)]
#[allow(non_camel_case_types)]
pub enum pkgwant {
    PKG_WANT_UNKNOWN,
    PKG_WANT_INSTALL,
    PKG_WANT_HOLD,
    PKG_WANT_DEINSTALL,
    PKG_WANT_PURGE,
    PKG_WANT_SENTINEL,
}

/// Package error flag values
#[repr(C)]
#[allow(non_camel_case_types)]
pub enum pkgeflag {
    PKG_EFLAG_OK = 0,
    PKG_EFLAG_REINSTREQ = 1,
    PKG_EFLAG_HOLD = 2,
    PKG_EFLAG_HOLD_REINSTREQ = 3,
}

/// Package status values
#[repr(C)]
#[allow(non_camel_case_types)]
pub enum pkgstatus {
    PKG_STATUS_NOTINSTALLED = 0,
    PKG_STATUS_UNPACKED = 1,
    PKG_STATUS_HALFCONFIGURED = 2,
    PKG_STATUS_HALFINSTALLED = 3,
    PKG_STATUS_CONFIGFILES = 4,
    PKG_STATUS_INSTALLED = 5,
    PKG_STATUS_TRIGGERSPENDING = 6,
    PKG_STATUS_TRIGGERSAWAITED = 7,
}

/// Package priority values
#[repr(C)]
#[allow(non_camel_case_types)]
pub enum pkgpriority {
    PKG_PRIO_REQUIRED = 0,
    PKG_PRIO_IMPORTANT = 1,
    PKG_PRIO_STANDARD = 2,
    PKG_PRIO_OPTIONAL = 3,
    PKG_PRIO_EXTRA = 4,
    PKG_PRIO_OTHER = 5,
    PKG_PRIO_UNKNOWN = 6,
}

/// Package information structure (opaque)
#[repr(C)]
pub struct pkginfo {
    _priv: [u8; 0],
}

/// Package binary information (opaque)
#[repr(C)]
pub struct pkgbin {
    _priv: [u8; 0],
}

/// Package set structure (opaque)
#[repr(C)]
pub struct pkgset {
    _priv: [u8; 0],
}

/// Variable buffer
#[repr(C)]
pub struct varbuf {
    pub buf: *mut c_char,
    pub size: usize,
    pub used: usize,
}

/// DPKG error structure
#[repr(C)]
pub struct dpkg_error {
    pub type_: c_int,
    pub msg: *mut c_char,
}

/// Error types
pub const DPKG_ERROR_OK: c_int = 0;
pub const DPKG_ERROR_WARNING: c_int = 1;
pub const DPKG_ERROR_ERROR: c_int = 2;
pub const DPKG_ERROR_FATAL: c_int = 3;

extern "C" {
    // Initialization and cleanup
    pub fn dpkg_program_init(name: *const c_char, err: *mut dpkg_error) -> c_int;
    pub fn dpkg_program_done(err: *mut dpkg_error) -> c_int;

    // Database functions
    pub fn modstatdb_init(err: *mut dpkg_error) -> c_int;
    pub fn modstatdb_done();
    pub fn modstatdb_open(err: *mut dpkg_error) -> c_int;
    pub fn modstatdb_close(err: *mut dpkg_error) -> c_int;

    // Package iteration
    pub fn pkg_db_find(name: *const c_char) -> *mut pkginfo;
    pub fn pkg_db_find_pkg(name: *const c_char, arch: *const c_char) -> *mut pkginfo;
    pub fn pkg_db_iter_new() -> *mut c_void;
    pub fn pkg_db_iter_free(iter: *mut c_void);
    pub fn pkg_db_iter_next(iter: *mut c_void) -> *mut pkginfo;
    pub fn pkg_db_count() -> c_int;

    // Package information
    pub fn pkg_name(pkg: *mut pkginfo) -> *const c_char;
    pub fn pkg_abbrev(pkg: *mut pkginfo) -> *const c_char;
    pub fn pkg_version(pkg: *mut pkginfo) -> *const c_char;
    pub fn pkg_architecture(pkg: *mut pkginfo) -> *const c_char;
    pub fn pkg_description(pkg: *mut pkginfo) -> *const c_char;
    pub fn pkg_maintainer(pkg: *mut pkginfo) -> *const c_char;
    pub fn pkg_source(pkg: *mut pkginfo) -> *const c_char;
    pub fn pkg_section(pkg: *mut pkginfo) -> *const c_char;
    pub fn pkg_filename(pkg: *mut pkginfo) -> *const c_char;
    pub fn pkg_installed_size(pkg: *mut pkginfo) -> usize;

    // Dependencies
    pub fn pkg_dep_iterate(pkg: *mut pkginfo, type_: c_int) -> *mut c_void;
    pub fn pkg_dep_next(dep: *mut c_void) -> *mut c_void;
    pub fn pkg_dep_name(dep: *mut c_void) -> *const c_char;
    pub fn pkg_dep_version(dep: *mut c_void) -> *const c_char;
    pub fn pkg_dep_relation(dep: *mut c_void) -> c_int;

    // Version comparison
    pub fn dpkg_version_compare(a: *const dpkg_version, b: *const dpkg_version) -> c_int;
    pub fn dpkg_version_parse(version: *const c_char, out: *mut c_void) -> c_int;

    // File list
    pub fn pkg_files_iterate(pkg: *mut pkginfo) -> *mut c_void;
    pub fn pkg_files_next(iter: *mut c_void) -> *mut c_char;
    pub fn pkg_files_iter_free(iter: *mut c_void);

    // Control file parsing
    pub fn parsedb(
        filename: *const c_char,
        flags: c_int,
        pkgp: *mut *mut pkginfo,
        err: *mut dpkg_error,
    ) -> c_int;

    // Variable buffer
    pub fn varbuf_init(vb: *mut varbuf);
    pub fn varbuf_destroy(vb: *mut varbuf);
    pub fn varbuf_add_char(vb: *mut varbuf, c: c_char);
    pub fn varbuf_add_str(vb: *mut varbuf, s: *const c_char);
    pub fn varbuf_printf(vb: *mut varbuf, fmt: *const c_char, ...) -> c_int;

    // Error handling
    pub fn dpkg_error_init(err: *mut dpkg_error);
    pub fn dpkg_error_destroy(err: *mut dpkg_error);
    pub fn dpkg_error_set(err: *mut dpkg_error, type_: c_int, fmt: *const c_char, ...) -> c_int;
}

// Dependency relation types
pub const DEP_DEPENDS: c_int = 0;
pub const DEP_PREDEPENDS: c_int = 1;
pub const DEP_RECOMMENDS: c_int = 2;
pub const DEP_SUGGESTS: c_int = 3;
pub const DEP_ENHANCES: c_int = 4;
pub const DEP_CONFLICTS: c_int = 5;
pub const DEP_BREAKS: c_int = 6;
pub const DEP_REPLACES: c_int = 7;

// Version relation operators
pub const DPKG_RELATION_NONE: c_int = 0;
pub const DPKG_RELATION_LE: c_int = 1; // <=
pub const DPKG_RELATION_GE: c_int = 2; // >=
pub const DPKG_RELATION_LT: c_int = 3; // <<
pub const DPKG_RELATION_GT: c_int = 4; // >>
pub const DPKG_RELATION_EQ: c_int = 5; // =

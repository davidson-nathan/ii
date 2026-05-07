//! Utility types and functions for DPKG

use std::ffi::c_int;

use super::sys;

/// Version relation operators
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionRelation {
    /// No relation
    None,
    /// Less than or equal (<=)
    LE,
    /// Greater than or equal (>=)
    GE,
    /// Strictly less than (<<)
    LT,
    /// Strictly greater than (>>)
    GT,
    /// Equal (=)
    EQ,
}

impl From<c_int> for VersionRelation {
    fn from(val: c_int) -> Self {
        match val {
            sys::DPKG_RELATION_LE => VersionRelation::LE,
            sys::DPKG_RELATION_GE => VersionRelation::GE,
            sys::DPKG_RELATION_LT => VersionRelation::LT,
            sys::DPKG_RELATION_GT => VersionRelation::GT,
            sys::DPKG_RELATION_EQ => VersionRelation::EQ,
            _ => VersionRelation::None,
        }
    }
}

impl std::fmt::Display for VersionRelation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VersionRelation::None => write!(f, ""),
            VersionRelation::LE => write!(f, "<="),
            VersionRelation::GE => write!(f, ">="),
            VersionRelation::LT => write!(f, "<<"),
            VersionRelation::GT => write!(f, ">>"),
            VersionRelation::EQ => write!(f, "="),
        }
    }
}

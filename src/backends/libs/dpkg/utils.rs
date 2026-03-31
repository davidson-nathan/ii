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

/// Dependency type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DependencyType {
    /// Required dependency
    Depends,
    /// Pre-dependency
    PreDepends,
    /// Recommended package
    Recommends,
    /// Suggested package
    Suggests,
    /// Enhances
    Enhances,
    /// Conflicts
    Conflicts,
    /// Breaks
    Breaks,
    /// Replaces
    Replaces,
}

impl From<c_int> for DependencyType {
    fn from(val: c_int) -> Self {
        match val {
            sys::DEP_DEPENDS => DependencyType::Depends,
            sys::DEP_PREDEPENDS => DependencyType::PreDepends,
            sys::DEP_RECOMMENDS => DependencyType::Recommends,
            sys::DEP_SUGGESTS => DependencyType::Suggests,
            sys::DEP_ENHANCES => DependencyType::Enhances,
            sys::DEP_CONFLICTS => DependencyType::Conflicts,
            sys::DEP_BREAKS => DependencyType::Breaks,
            sys::DEP_REPLACES => DependencyType::Replaces,
            _ => DependencyType::Depends,
        }
    }
}

impl std::fmt::Display for DependencyType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DependencyType::Depends => write!(f, "Depends"),
            DependencyType::PreDepends => write!(f, "Pre-Depends"),
            DependencyType::Recommends => write!(f, "Recommends"),
            DependencyType::Suggests => write!(f, "Suggests"),
            DependencyType::Enhances => write!(f, "Enhances"),
            DependencyType::Conflicts => write!(f, "Conflicts"),
            DependencyType::Breaks => write!(f, "Breaks"),
            DependencyType::Replaces => write!(f, "Replaces"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_relation_from_c_int() {
        assert_eq!(
            VersionRelation::from(sys::DPKG_RELATION_LE),
            VersionRelation::LE
        );
        assert_eq!(
            VersionRelation::from(sys::DPKG_RELATION_GE),
            VersionRelation::GE
        );
        assert_eq!(
            VersionRelation::from(sys::DPKG_RELATION_LT),
            VersionRelation::LT
        );
        assert_eq!(
            VersionRelation::from(sys::DPKG_RELATION_GT),
            VersionRelation::GT
        );
        assert_eq!(
            VersionRelation::from(sys::DPKG_RELATION_EQ),
            VersionRelation::EQ
        );
    }

    #[test]
    fn test_version_relation_display() {
        assert_eq!(format!("{}", VersionRelation::LE), "<=");
        assert_eq!(format!("{}", VersionRelation::GE), ">=");
        assert_eq!(format!("{}", VersionRelation::LT), "<<");
        assert_eq!(format!("{}", VersionRelation::GT), ">>");
        assert_eq!(format!("{}", VersionRelation::EQ), "=");
        assert_eq!(format!("{}", VersionRelation::None), "");
    }

    #[test]
    fn test_version_relation_debug() {
        let rel = VersionRelation::EQ;
        let debug_str = format!("{:?}", rel);
        assert!(debug_str.contains("EQ"));
    }

    #[test]
    fn test_dependency_type_from_c_int() {
        assert_eq!(
            DependencyType::from(sys::DEP_DEPENDS),
            DependencyType::Depends
        );
        assert_eq!(
            DependencyType::from(sys::DEP_PREDEPENDS),
            DependencyType::PreDepends
        );
        assert_eq!(
            DependencyType::from(sys::DEP_RECOMMENDS),
            DependencyType::Recommends
        );
        assert_eq!(
            DependencyType::from(sys::DEP_CONFLICTS),
            DependencyType::Conflicts
        );
    }

    #[test]
    fn test_dependency_type_display() {
        assert_eq!(format!("{}", DependencyType::Depends), "Depends");
        assert_eq!(format!("{}", DependencyType::PreDepends), "Pre-Depends");
        assert_eq!(format!("{}", DependencyType::Conflicts), "Conflicts");
    }

    #[test]
    fn test_version_relation_clone() {
        let rel = VersionRelation::EQ;
        let cloned = rel.clone();
        assert_eq!(rel, cloned);
    }

    #[test]
    fn test_version_relation_copy() {
        let rel = VersionRelation::EQ;
        let copied = rel;
        assert_eq!(rel, copied);
    }

    #[test]
    fn test_dependency_type_clone() {
        let dep = DependencyType::Depends;
        let cloned = dep.clone();
        assert_eq!(dep, cloned);
    }
}

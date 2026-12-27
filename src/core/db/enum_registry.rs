//! Extensible enum validation and legacy-alias normalization.
//!
//! Enum columns are stored as plain TEXT without SQL CHECK constraints.
//! The registry is the single place to register a new variant.

/// Spec for one enum column: canonical values and legacy aliases.
#[derive(Debug, Clone, Copy)]
pub struct EnumSpec {
    pub canonical: &'static [&'static str],
    pub aliases: &'static [(&'static str, &'static str)],
}

/// `packages.source_type` / `operations.source_type`.
pub const SOURCE_TYPE: EnumSpec = EnumSpec {
    canonical: &[
        "native",
        "git",
        "git-github",
        "git-gitlab",
        "tar",
        "url",
        "local",
        "manual",
        "appimage",
        "flatpak",
        "cross-deb",
        "cross-rpm",
        "cross-zst",
        "language",
    ],
    // Short CLI / operations tags map to packages-table long forms.
    aliases: &[
        ("github", "git-github"),
        ("gitlab", "git-gitlab"),
        ("sys", "native"),
        ("deb", "cross-deb"),
        ("rpm", "cross-rpm"),
        ("zst", "cross-zst"),
        ("app", "appimage"),
        ("fpk", "flatpak"),
        ("tarball", "tar"),
        ("lang", "language"),
    ],
};

/// `packages.install_mode`.
pub const INSTALL_MODE: EnumSpec = EnumSpec {
    canonical: &[
        "native", "git", "archive", "url", "local", "manual", "user", "system",
    ],
    aliases: &[],
};

/// `packages.status`.
pub const PACKAGE_STATUS: EnumSpec = EnumSpec {
    canonical: &["installed", "removed", "broken"],
    aliases: &[],
};

/// `package_files.file_type` / `file_manifests.file_type`.
pub const FILE_TYPE: EnumSpec = EnumSpec {
    canonical: &[
        "binary",
        "library",
        "desktop-entry",
        "config",
        "data",
        "cache",
        "manual",
        "other",
    ],
    aliases: &[],
};

/// `operations.action` / `transaction_items.action`.
pub const ACTION: EnumSpec = EnumSpec {
    canonical: &[
        "install",
        "update",
        "remove",
        "repair",
        "verify",
        "check",
        "rollback",
        "config",
        "install-sys",
        "install-cross",
        "install-git",
        "install-appimage",
        "install-flatpak",
        "purge",
    ],
    aliases: &[],
};

/// `transactions.status`.
pub const TRANSACTION_STATUS: EnumSpec = EnumSpec {
    canonical: &[
        "pending",
        "running",
        "completed",
        "failed",
        "committed",
        "rolled_back",
    ],
    aliases: &[("rolled-back", "rolled_back")],
};

/// `system_snapshots.snapshot_type`.
pub const SNAPSHOT_TYPE: EnumSpec = EnumSpec {
    canonical: &["manual", "auto", "pre_tx", "post_tx"],
    aliases: &[
        ("automatic", "auto"),
        ("pre-transaction", "pre_tx"),
        ("post-transaction", "post_tx"),
    ],
};

/// `repositories.repo_type`.
pub const REPO_TYPE: EnumSpec = EnumSpec {
    canonical: &[
        "native", "git", "github", "gitlab", "tar", "tarball", "url", "local", "deb", "rpm", "zst",
    ],
    aliases: &[],
};

/// `repositories.sync_status`.
pub const SYNC_STATUS: EnumSpec = EnumSpec {
    canonical: &[
        "synced", "pending", "failed", "disabled", "orphaned", "drifted",
    ],
    aliases: &[],
};

/// Normalize a value through aliases; return the canonical form if known.
///
/// Returns `None` only when the value is neither canonical nor an alias
/// (callers may treat that as unknown/forward-compatible).
pub fn canonicalize(spec: &EnumSpec, value: &str) -> Option<&'static str> {
    for &c in spec.canonical {
        if c.eq_ignore_ascii_case(value) {
            return Some(c);
        }
    }
    for &(alias, canonical) in spec.aliases {
        if alias.eq_ignore_ascii_case(value) {
            return Some(canonical);
        }
    }
    None
}

/// Whether `value` is allowed for write (canonical or known alias).
pub fn is_allowed(spec: &EnumSpec, value: &str) -> bool {
    canonicalize(spec, value).is_some()
}

/// Canonicalize for storage; return `ValidationError` message if unknown.
pub fn require_canonical(spec: &EnumSpec, value: &str, field: &str) -> Result<String, String> {
    match canonicalize(spec, value) {
        Some(c) => Ok(c.to_string()),
        None => Err(format!("Unknown {}: {}", field, value)),
    }
}

/// Normalize on read: map aliases to canonical, leave unknown values unchanged.
pub fn normalize_read(spec: &EnumSpec, value: &str) -> String {
    canonicalize(spec, value)
        .map(|c| c.to_string())
        .unwrap_or_else(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transaction_status_aliases() {
        assert_eq!(
            canonicalize(&TRANSACTION_STATUS, "rolled-back"),
            Some("rolled_back")
        );
        assert_eq!(
            canonicalize(&TRANSACTION_STATUS, "rolled_back"),
            Some("rolled_back")
        );
        assert!(canonicalize(&TRANSACTION_STATUS, "bogus").is_none());
    }

    #[test]
    fn snapshot_type_aliases() {
        assert_eq!(canonicalize(&SNAPSHOT_TYPE, "automatic"), Some("auto"));
        assert_eq!(
            canonicalize(&SNAPSHOT_TYPE, "pre-transaction"),
            Some("pre_tx")
        );
        assert_eq!(
            canonicalize(&SNAPSHOT_TYPE, "post-transaction"),
            Some("post_tx")
        );
    }

    #[test]
    fn source_type_aliases() {
        assert_eq!(canonicalize(&SOURCE_TYPE, "github"), Some("git-github"));
        assert_eq!(canonicalize(&SOURCE_TYPE, "git-github"), Some("git-github"));
        assert_eq!(canonicalize(&SOURCE_TYPE, "rpm"), Some("cross-rpm"));
        assert_eq!(canonicalize(&SOURCE_TYPE, "deb"), Some("cross-deb"));
        assert_eq!(canonicalize(&SOURCE_TYPE, "zst"), Some("cross-zst"));
        assert_eq!(canonicalize(&SOURCE_TYPE, "sys"), Some("native"));
        assert_eq!(canonicalize(&SOURCE_TYPE, "app"), Some("appimage"));
        assert_eq!(canonicalize(&SOURCE_TYPE, "fpk"), Some("flatpak"));
    }
}

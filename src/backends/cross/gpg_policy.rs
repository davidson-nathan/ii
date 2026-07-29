//! Shared GPG verification policy for cross-distro repository backends.
//!
//! Both DEB and RPM parsers use this module to gate unsigned metadata
//! behind an explicit `allow_unsigned = true` opt-in, ensuring
//! consistent fail-closed behavior across package formats.

use crate::core::errors::{IiError, Result};

/// Gate unsigned repository metadata behind an explicit opt-in.
///
/// Call this when no GPG key is available (or configured) for a repository
/// and you need to decide whether to proceed without signature verification.
///
/// Returns `Ok(())` if `allow_unsigned` is `true` (after logging a warning).
/// Returns `Err(SecurityError)` if `allow_unsigned` is `false`.
pub fn gate_unsigned_metadata(
    allow_unsigned: bool,
    repo_name: &str,
    suppress_warnings: bool,
) -> Result<()> {
    if allow_unsigned {
        if !suppress_warnings {
            tracing::warn!(
                "Repo '{}' has no GPG key and allow_unsigned=true; \
                 skipping signature verification.",
                repo_name
            );
        } else {
            tracing::debug!(
                "Repo '{}' has no GPG key and allow_unsigned=true; \
                 skipping signature verification.",
                repo_name
            );
        }
        Ok(())
    } else {
        Err(IiError::SecurityError {
            reason: format!("Repo '{}' has no GPG key", repo_name),
            context: "Set allow_unsigned = true only for trusted local mirrors.".to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_key_and_not_allowed_returns_security_error() {
        let result = gate_unsigned_metadata(false, "test-repo", false);
        assert!(result.is_err());
        match result.unwrap_err() {
            IiError::SecurityError { reason, context } => {
                assert!(reason.contains("test-repo"));
                assert!(context.contains("allow_unsigned"));
            }
            other => panic!("expected SecurityError, got {:?}", other),
        }
    }

    #[test]
    fn without_key_and_allowed_returns_ok() {
        let result = gate_unsigned_metadata(true, "test-repo", false);
        assert!(result.is_ok());
    }

    #[test]
    fn suppressed_warnings_does_not_panic() {
        let result = gate_unsigned_metadata(true, "test-repo", true);
        assert!(result.is_ok());
    }

    #[test]
    fn error_message_includes_repo_name() {
        let err = gate_unsigned_metadata(false, "my-deb-repo", false).unwrap_err();
        let msg = format!("{}", err);
        assert!(msg.contains("my-deb-repo"));
    }
}

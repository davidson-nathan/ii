//! Package and path policy (blocklist).
//!
//! Operators can ban package names and install path prefixes so that install
//! and update fail hard *before* mutating the system. An empty policy is a
//! no-op with no user-visible overhead.

use std::path::{Path, PathBuf};

use crate::core::errors::{IiError, Result};

/// Policy controlling which packages and paths ii may install or update.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackagePolicy {
    /// Banned package names (exact, case-insensitive) or simple globs (`*foo*`).
    pub banned_packages: Vec<String>,
    /// Banned install path prefixes (canonicalized when possible).
    pub banned_paths: Vec<PathBuf>,
}

impl PackagePolicy {
    /// True when nothing is banned (feature fully transparent).
    pub fn is_empty(&self) -> bool {
        self.banned_packages.is_empty() && self.banned_paths.is_empty()
    }

    /// Parse from a TOML table (`[policy]` section).
    pub fn from_toml_table(table: &toml::value::Table) -> Result<Self> {
        let mut policy = Self::default();

        if let Some(packages) = table.get("banned_packages") {
            policy.banned_packages = parse_string_array(packages, "banned_packages")?;
        }
        if let Some(paths) = table.get("banned_paths") {
            let raw = parse_string_array(paths, "banned_paths")?;
            policy.banned_paths = raw.into_iter().map(PathBuf::from).collect();
        }

        // Normalize package names (trim, drop empties)
        policy.banned_packages = policy
            .banned_packages
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        policy.banned_paths = policy
            .banned_paths
            .into_iter()
            .filter(|p| !p.as_os_str().is_empty())
            .collect();

        Ok(policy)
    }

    /// Check a single package name (or CLI spec with prefix/slot).
    ///
    /// Returns `Ok(())` when allowed, or `Err(PolicyViolation)` when banned.
    pub fn check_package(&self, package_spec: &str) -> Result<()> {
        if self.banned_packages.is_empty() {
            return Ok(());
        }

        let candidates = package_name_candidates(package_spec);
        for candidate in &candidates {
            if let Some(rule) = self.matching_package_rule(candidate) {
                return Err(IiError::PolicyViolation(format!(
                    "package '{}' is banned by policy (matched rule '{}')",
                    package_spec, rule
                )));
            }
        }
        Ok(())
    }

    /// Check every package in a planned transaction.
    ///
    /// `required_by` is optional context for transitive bans
    /// (e.g. `"pulled as a dependency of firefox"`).
    pub fn check_packages<'a, I>(&self, packages: I) -> Result<()>
    where
        I: IntoIterator<Item = &'a str>,
    {
        if self.banned_packages.is_empty() {
            return Ok(());
        }
        for pkg in packages {
            self.check_package(pkg)?;
        }
        Ok(())
    }

    /// Check packages with optional "required by" dependency context.
    pub fn check_packages_with_context(
        &self,
        packages: &[(String, Option<String>)],
    ) -> Result<()> {
        if self.banned_packages.is_empty() {
            return Ok(());
        }
        for (pkg, required_by) in packages {
            if let Err(IiError::PolicyViolation(msg)) = self.check_package(pkg) {
                if let Some(parent) = required_by {
                    return Err(IiError::PolicyViolation(format!(
                        "{}; required by '{}'",
                        msg, parent
                    )));
                }
                return Err(IiError::PolicyViolation(msg));
            }
        }
        Ok(())
    }

    /// Check that an install path is not under a banned prefix.
    pub fn check_path(&self, path: &Path) -> Result<()> {
        if self.banned_paths.is_empty() {
            return Ok(());
        }

        let path_str = path.to_string_lossy();
        for banned in &self.banned_paths {
            let banned_str = banned.to_string_lossy();
            if path_is_under(&path_str, &banned_str) {
                return Err(IiError::PolicyViolation(format!(
                    "install path '{}' is banned by policy (matched '{}')",
                    path.display(),
                    banned.display()
                )));
            }
        }
        Ok(())
    }

    /// Full pre-flight for a planned install/update operation.
    pub fn check_plan(&self, packages: &[&str], paths: &[&Path]) -> Result<()> {
        if self.is_empty() {
            return Ok(());
        }
        self.check_packages(packages.iter().copied())?;
        for path in paths {
            self.check_path(path)?;
        }
        Ok(())
    }

    fn matching_package_rule(&self, name: &str) -> Option<&str> {
        let name_lower = name.to_ascii_lowercase();
        for rule in &self.banned_packages {
            if rule_matches(rule, &name_lower) {
                return Some(rule.as_str());
            }
        }
        None
    }
}

fn parse_string_array(value: &toml::Value, field: &str) -> Result<Vec<String>> {
    let arr = value.as_array().ok_or_else(|| {
        IiError::ConfigParseError(format!("policy.{} must be an array of strings", field))
    })?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let s = item.as_str().ok_or_else(|| {
            IiError::ConfigParseError(format!("policy.{} entries must be strings", field))
        })?;
        out.push(s.to_string());
    }
    Ok(out)
}

/// Extract candidate package names from a CLI package specification.
///
/// Handles prefixes (`deb:`, `git:`, …), slots (`pkg@1.0`), and git URLs.
pub fn package_name_candidates(spec: &str) -> Vec<String> {
    let mut candidates = Vec::new();
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return candidates;
    }

    candidates.push(trimmed.to_string());

    // Strip known type prefixes
    let without_prefix = strip_package_prefix(trimmed);
    if without_prefix != trimmed {
        candidates.push(without_prefix.to_string());
    }

    // Slot: name@slot
    let base = without_prefix;
    if let Some((name, _slot)) = base.split_once('@') {
        if !name.is_empty() {
            candidates.push(name.to_string());
        }
    }

    // Git URL / owner/repo → last path segment
    if let Some(repo) = git_repo_name(base) {
        candidates.push(repo);
    }

    // Flatpak id: org.foo.Bar → full id already covered; also last segment
    if base.contains('.') {
        if let Some(last) = base.rsplit('.').next() {
            if !last.is_empty() {
                candidates.push(last.to_string());
            }
        }
    }

    // Dedup while preserving order
    let mut seen = std::collections::HashSet::new();
    candidates.retain(|c| seen.insert(c.to_ascii_lowercase()));
    candidates
}

fn strip_package_prefix(spec: &str) -> &str {
    const PREFIXES: &[&str] = &[
        "deb:", "rpm:", "zst:", "tar:", "tarball:", "git:", "url:", "appi:", "appimage:", "flatpak:",
        "fp:",
    ];
    for prefix in PREFIXES {
        if let Some(rest) = spec.strip_prefix(prefix) {
            // Also handle "git:https://..."
            return rest;
        }
    }
    // Case-insensitive prefix strip for common forms
    let lower = spec.to_ascii_lowercase();
    for prefix in PREFIXES {
        if lower.starts_with(prefix) {
            return &spec[prefix.len()..];
        }
    }
    spec
}

fn git_repo_name(spec: &str) -> Option<String> {
    let s = spec
        .trim_end_matches('/')
        .trim_end_matches(".git");
    // https://github.com/owner/repo or owner/repo
    if s.contains("github.com/") || s.contains("gitlab.com/") || s.contains("://") {
        return s
            .rsplit('/')
            .next()
            .filter(|p| !p.is_empty())
            .map(|p| p.to_string());
    }
    if s.contains('/') && !s.starts_with('/') {
        // owner/repo form
        return s
            .rsplit('/')
            .next()
            .filter(|p| !p.is_empty())
            .map(|p| p.to_string());
    }
    None
}

/// Simple glob match: `*` matches any substring. Case-insensitive rule already lowercased name.
fn rule_matches(rule: &str, name_lower: &str) -> bool {
    let rule_lower = rule.to_ascii_lowercase();
    if !rule_lower.contains('*') {
        return rule_lower == name_lower;
    }
    // Split on * and match sequential segments
    let parts: Vec<&str> = rule_lower.split('*').collect();
    if parts.is_empty() {
        return true;
    }
    let mut rest = name_lower;
    // First segment must be prefix if rule does not start with *
    if !rule_lower.starts_with('*') {
        if let Some(first) = parts.first() {
            if !rest.starts_with(first) {
                return false;
            }
            rest = &rest[first.len()..];
        }
        for part in parts.iter().skip(1) {
            if part.is_empty() {
                continue;
            }
            if let Some(idx) = rest.find(part) {
                rest = &rest[idx + part.len()..];
            } else {
                return false;
            }
        }
    } else {
        for part in &parts {
            if part.is_empty() {
                continue;
            }
            if let Some(idx) = rest.find(part) {
                rest = &rest[idx + part.len()..];
            } else {
                return false;
            }
        }
    }
    // If rule does not end with *, rest must be empty after last part
    if !rule_lower.ends_with('*') {
        // Last non-empty part already consumed; rest should be empty only if we
        // anchored the end. After consuming all parts, any trailing rest fails.
        return rest.is_empty() || parts.last().map(|p| p.is_empty()).unwrap_or(false);
    }
    true
}

fn path_is_under(path: &str, banned_prefix: &str) -> bool {
    let path = path.trim_end_matches('/');
    let banned = banned_prefix.trim_end_matches('/');
    if banned.is_empty() {
        return false;
    }
    path == banned || path.starts_with(&format!("{}/", banned))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_policy_allows_everything() {
        let policy = PackagePolicy::default();
        assert!(policy.is_empty());
        assert!(policy.check_package("vim").is_ok());
        assert!(policy.check_path(Path::new("/opt/app")).is_ok());
        assert!(policy.check_plan(&["vim", "curl"], &[]).is_ok());
    }

    #[test]
    fn bans_exact_package_name() {
        let policy = PackagePolicy {
            banned_packages: vec!["steam".to_string()],
            banned_paths: vec![],
        };
        assert!(policy.check_package("steam").is_err());
        assert!(policy.check_package("vim").is_ok());
    }

    #[test]
    fn bans_are_case_insensitive() {
        let policy = PackagePolicy {
            banned_packages: vec!["Steam".to_string()],
            banned_paths: vec![],
        };
        assert!(policy.check_package("STEAM").is_err());
        assert!(policy.check_package("steam").is_err());
    }

    #[test]
    fn strips_type_prefix_and_slot() {
        let policy = PackagePolicy {
            banned_packages: vec!["evil".to_string()],
            banned_paths: vec![],
        };
        assert!(policy.check_package("deb:evil").is_err());
        assert!(policy.check_package("tar:evil@1.0").is_err());
        assert!(policy.check_package("git:evil").is_err());
    }

    #[test]
    fn bans_git_repo_name_from_url() {
        let policy = PackagePolicy {
            banned_packages: vec!["malware".to_string()],
            banned_paths: vec![],
        };
        assert!(policy
            .check_package("git:https://github.com/evil/malware")
            .is_err());
    }

    #[test]
    fn glob_suffix_and_prefix() {
        let policy = PackagePolicy {
            banned_packages: vec!["*-nightly".to_string(), "test-*".to_string()],
            banned_paths: vec![],
        };
        assert!(policy.check_package("app-nightly").is_err());
        assert!(policy.check_package("test-tool").is_err());
        assert!(policy.check_package("app-stable").is_ok());
    }

    #[test]
    fn bans_path_prefixes() {
        let policy = PackagePolicy {
            banned_packages: vec![],
            banned_paths: vec![PathBuf::from("/opt/forbidden")],
        };
        assert!(policy
            .check_path(Path::new("/opt/forbidden/app"))
            .is_err());
        assert!(policy.check_path(Path::new("/opt/forbidden")).is_err());
        assert!(policy.check_path(Path::new("/opt/allowed/app")).is_ok());
    }

    #[test]
    fn check_plan_fails_on_first_banned() {
        let policy = PackagePolicy {
            banned_packages: vec!["bad".to_string()],
            banned_paths: vec![],
        };
        let err = policy.check_plan(&["good", "bad", "also"], &[]).unwrap_err();
        assert!(matches!(err, IiError::PolicyViolation(_)));
        let msg = err.to_string();
        assert!(msg.contains("bad"));
        assert!(msg.contains("banned"));
    }

    #[test]
    fn transitive_context_in_message() {
        let policy = PackagePolicy {
            banned_packages: vec!["libevil".to_string()],
            banned_paths: vec![],
        };
        let plan = vec![
            ("app".to_string(), None),
            ("libevil".to_string(), Some("app".to_string())),
        ];
        let err = policy.check_packages_with_context(&plan).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("libevil"));
        assert!(msg.contains("required by 'app'"));
    }

    #[test]
    fn from_toml_table_parses_arrays() {
        let toml_str = r#"
            banned_packages = ["a", "b"]
            banned_paths = ["/x", "/y"]
        "#;
        let value: toml::Value = toml::from_str(toml_str).unwrap();
        let table = value.as_table().unwrap();
        let policy = PackagePolicy::from_toml_table(table).unwrap();
        assert_eq!(policy.banned_packages, vec!["a", "b"]);
        assert_eq!(
            policy.banned_paths,
            vec![PathBuf::from("/x"), PathBuf::from("/y")]
        );
    }

    #[test]
    fn package_name_candidates_cover_common_forms() {
        let c = package_name_candidates("tar:code@1.90");
        assert!(c.iter().any(|x| x == "code"));
        assert!(c.iter().any(|x| x == "code@1.90" || x == "tar:code@1.90"));
    }
}

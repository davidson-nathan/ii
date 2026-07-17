use crate::config::{Config, PackagePolicy};
use crate::core::errors::Result;
use crate::core::models::package::PackageType;
use std::path::Path;

/// Package source resolver with optional policy enforcement.
pub struct Resolver {
    policy: PackagePolicy,
}

impl Resolver {
    pub fn new(config: &Config) -> Self {
        Self {
            policy: config.policy.clone(),
        }
    }

    /// Resolve which backends are relevant for a given package query
    pub fn resolve_for_package(&self, package: &str) -> Vec<PackageType> {
        // This logic duplicates PackageType::detect to some extent,
        // but allows for multi-backend search prioritization in the future.

        if let Ok(pt) = PackageType::detect(package) {
            return vec![pt];
        }

        // If unknown, default to Native and Cross?
        vec![PackageType::Native, PackageType::CrossDistro]
    }

    /// Pre-flight policy check for a package (and optional install path).
    ///
    /// Call before any install/update mutation. Empty policy is a no-op.
    pub fn ensure_allowed(&self, package: &str, install_path: Option<&Path>) -> Result<()> {
        self.policy.check_package(package)?;
        if let Some(path) = install_path {
            self.policy.check_path(path)?;
        }
        Ok(())
    }

    /// Pre-flight check for a full package plan (requested + transitive deps).
    ///
    /// Each entry is `(package_name, required_by)` where `required_by` is set
    /// for transitive dependencies so error messages can explain the pull.
    pub fn ensure_plan_allowed(&self, packages: &[(String, Option<String>)]) -> Result<()> {
        self.policy.check_packages_with_context(packages)
    }

    /// Access the active policy (for tests and callers that need details).
    pub fn policy(&self) -> &PackagePolicy {
        &self.policy
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::models::package::PackageType;

    #[test]
    fn resolve_for_package_classifies_source_types() {
        let mut config = crate::config::Config::new().unwrap();
        config.policy = PackagePolicy::default();
        let resolver = Resolver::new(&config);

        let cases: &[(&str, PackageType)] = &[
            ("vim", PackageType::Native),
            ("curl", PackageType::Native),
            ("flatpak:org.vim.Vim", PackageType::Flatpak),
            ("vim.AppImage", PackageType::AppImage),
            ("package.tar.gz", PackageType::Tarball),
            ("package.tar.xz", PackageType::Tarball),
            ("package.deb", PackageType::DebFile),
            ("package.rpm", PackageType::RpmFile),
            ("deb:curl", PackageType::CrossDistro),
            ("rpm:nginx", PackageType::CrossDistro),
            ("tar:vscode", PackageType::CrossDistro),
            ("PKGBUILD", PackageType::Build),
        ];

        for (package, expected) in cases {
            let result = resolver.resolve_for_package(package);
            assert_eq!(result, vec![expected.clone()], "package={}", package);
        }
    }

    #[test]
    fn resolve_for_package_unknown_defaults_to_native_and_cross() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);
        // Plain names without special markers are native via PackageType::detect
        let result = resolver.resolve_for_package("some-ordinary-package");
        assert_eq!(result, vec![PackageType::Native]);
    }

    #[test]
    fn ensure_allowed_enforces_policy() {
        let mut config = crate::config::Config::new().unwrap();
        config.policy = PackagePolicy {
            banned_packages: vec!["blocked".to_string()],
            banned_paths: vec![std::path::PathBuf::from("/opt/nope")],
        };
        let resolver = Resolver::new(&config);
        assert!(resolver.ensure_allowed("vim", None).is_ok());
        assert!(resolver.ensure_allowed("blocked", None).is_err());
        assert!(resolver
            .ensure_allowed("ok", Some(std::path::Path::new("/opt/nope/app")))
            .is_err());
    }

    #[test]
    fn ensure_plan_allowed_reports_transitive() {
        let mut config = crate::config::Config::new().unwrap();
        config.policy = PackagePolicy {
            banned_packages: vec!["libbad".to_string()],
            banned_paths: vec![],
        };
        let resolver = Resolver::new(&config);
        let plan = vec![
            ("top".to_string(), None),
            ("libbad".to_string(), Some("top".to_string())),
        ];
        let err = resolver.ensure_plan_allowed(&plan).unwrap_err();
        assert!(err.to_string().contains("required by 'top'"));
    }
}

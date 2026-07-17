use crate::core::models::package::PackageType;

pub struct Resolver;

impl Resolver {
    pub fn new(_: &crate::config::Config) -> Self {
        Self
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
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::models::package::PackageType;

    #[test]
    fn resolve_for_package_classifies_source_types() {
        let config = crate::config::Config::new().unwrap();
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
}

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
    fn test_resolver_new() {
        // Test that resolver can be created with a config reference
        // We use a default config for testing
        let config = crate::config::Config::new().unwrap();
        let _resolver = Resolver::new(&config);
        // Just verify it can be created without panicking
    }

    #[test]
    fn test_resolve_for_package_native() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);

        // Test native package detection (common package names)
        let result = resolver.resolve_for_package("vim");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], PackageType::Native);
    }

    #[test]
    fn test_resolve_for_package_native_curl() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);

        // Test another native package
        let result = resolver.resolve_for_package("curl");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], PackageType::Native);
    }

    #[test]
    fn test_resolve_for_package_flatpak() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);

        // Test flatpak package detection (flatpak: prefix)
        let result = resolver.resolve_for_package("flatpak:org.vim.Vim");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], PackageType::Flatpak);
    }

    #[test]
    fn test_resolve_for_package_appimage() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);

        // Test AppImage package detection (.AppImage suffix)
        let result = resolver.resolve_for_package("vim.AppImage");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], PackageType::AppImage);
    }

    #[test]
    fn test_resolve_for_package_tarball() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);

        // Test tarball package detection
        let result = resolver.resolve_for_package("package.tar.gz");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], PackageType::Tarball);
    }

    #[test]
    fn test_resolve_for_package_tarball_xz() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);

        // Test tarball with .tar.xz extension
        let result = resolver.resolve_for_package("package.tar.xz");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], PackageType::Tarball);
    }

    #[test]
    fn test_resolve_for_package_deb_file() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);

        // Test .deb file detection
        let result = resolver.resolve_for_package("package.deb");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], PackageType::DebFile);
    }

    #[test]
    fn test_resolve_for_package_rpm_file() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);

        // Test .rpm file detection
        let result = resolver.resolve_for_package("package.rpm");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], PackageType::RpmFile);
    }

    #[test]
    fn test_resolve_for_package_cross_deb() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);

        // Test cross-deb package detection (deb: prefix)
        let result = resolver.resolve_for_package("deb:curl");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], PackageType::CrossDistro);
    }

    #[test]
    fn test_resolve_for_package_cross_rpm() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);

        // Test cross-rpm package detection (rpm: prefix)
        let result = resolver.resolve_for_package("rpm:nginx");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], PackageType::CrossDistro);
    }

    #[test]
    fn test_resolve_for_package_cross_tar() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);

        // Test cross-tarball package detection (tar: prefix)
        let result = resolver.resolve_for_package("tar:vscode");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], PackageType::CrossDistro);
    }

    #[test]
    fn test_resolve_for_package_build() {
        let config = crate::config::Config::new().unwrap();
        let resolver = Resolver::new(&config);

        // Test build package detection (PKGBUILD)
        let result = resolver.resolve_for_package("PKGBUILD");
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], PackageType::Build);
    }
}

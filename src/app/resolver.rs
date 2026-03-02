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

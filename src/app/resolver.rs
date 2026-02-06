use crate::config::Config;
use crate::core::models::package::PackageType;
// use crate::backends::traits::PackageBackend;

pub struct Resolver<'a> {
    config: &'a Config,
}

impl<'a> Resolver<'a> {
    pub fn new(config: &'a Config) -> Self {
        Self { config }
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

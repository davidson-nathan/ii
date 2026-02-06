use crate::core::errors::Result;

use crate::core::capabilities::Capabilities;

#[derive(Debug, Clone)]
pub struct ResolveRequest {
    pub package: String,
    pub version: Option<String>,
}

pub struct Plan {
    pub steps: Vec<String>, // Placeholder
}

pub trait PackageBackend: Send + Sync {
    fn name(&self) -> &str;
    fn capabilities(&self) -> Capabilities;
    fn check_installed(&self, package: &str) -> Result<bool>;
}

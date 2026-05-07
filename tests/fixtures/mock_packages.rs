//! Mock package fixtures for integration tests

use ii::core::models::package_data::PackageData;

/// Mock package for testing
pub struct MockPackage {
    pub name: String,
    pub version: String,
    pub source_type: String,
    pub install_path: String,
    pub binary_path: String,
    pub slot: String,
}

impl MockPackage {
    /// Create a new GitHub package mock
    pub fn github(name: &str, version: &str) -> Self {
        MockPackage {
            name: name.to_string(),
            version: version.to_string(),
            source_type: "git-github".to_string(),
            install_path: format!("/tmp/test/ii/apps/{}", name),
            binary_path: format!("/tmp/test/bin/{}", name),
            slot: "default".to_string(),
        }
    }
    
    /// Create a new native package mock
    pub fn native(name: &str, version: &str) -> Self {
        MockPackage {
            name: name.to_string(),
            version: version.to_string(),
            source_type: "native".to_string(),
            install_path: format!("/usr/bin/{}", name),
            binary_path: format!("/usr/bin/{}", name),
            slot: "default".to_string(),
        }
    }
    
    /// Create a GitHub package with a specific slot
    pub fn with_slot(mut self, slot: &str) -> Self {
        self.slot = slot.to_string();
        if slot != "default" {
            self.binary_path = format!("{}-{}", self.binary_path, slot);
        }
        self
    }
    
    /// Convert to PackageData model
    #[allow(dead_code)]
    pub fn to_package_data(&self) -> PackageData {
        PackageData::new(
            self.name.clone(),
            self.version.clone(),
            self.source_type.clone(),
            crate::core::models::package_data::PackageStatus::Installed,
            false,
            self.install_path.clone(),
            self.binary_path.clone(),
            self.slot.clone(),
        )
    }
}

/// Test package names that are small and fast to install
pub const FAST_PACKAGES: &[&str] = &["bat", "exa", "ripgrep"];

/// Get a test package for GitHub installation
#[cfg(test)]
pub fn fast_github_package() -> MockPackage {
    MockPackage::github("bat", "0.24.0")
}
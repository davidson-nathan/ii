//! Test environment helpers for integration tests

use tempfile::TempDir;
use std::path::PathBuf;

/// Test environment with temporary directories
pub struct TestEnv {
    pub temp_dir: TempDir,
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub data_dir: PathBuf,
    pub bin_dir: PathBuf,
}

impl TestEnv {
    /// Create a new test environment
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let temp_dir = TempDir::new()?;
        
        let config_dir = temp_dir.path().join("config");
        let cache_dir = temp_dir.path().join("cache");
        let data_dir = temp_dir.path().join("data");
        let bin_dir = temp_dir.path().join("bin");
        
        std::fs::create_dir_all(&config_dir)?;
        std::fs::create_dir_all(&cache_dir)?;
        std::fs::create_dir_all(&data_dir)?;
        std::fs::create_dir_all(&bin_dir)?;
        
        Ok(TestEnv {
            temp_dir,
            config_dir,
            cache_dir,
            data_dir,
            bin_dir,
        })
    }
    
    /// Set environment variables for this test env
    pub fn set_env_vars(&self) {
        std::env::set_var("II_CONFIG_DIR", self.config_dir.to_str().unwrap());
        std::env::set_var("II_CACHE_DIR", self.cache_dir.to_str().unwrap());
        std::env::set_var("II_DATA_DIR", self.data_dir.to_str().unwrap());
    }
    
    /// Clean up environment variables
    pub fn cleanup_env_vars(&self) {
        std::env::remove_var("II_CONFIG_DIR");
        std::env::remove_var("II_CACHE_DIR");
        std::env::remove_var("II_DATA_DIR");
    }
}

#[cfg(test)]
pub fn test_env() -> Result<TestEnv, Box<dyn std::error::Error>> {
    TestEnv::new()
}
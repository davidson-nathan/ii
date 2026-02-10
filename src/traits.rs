use std::path::Path;
use crate::core::errors::Result;

/// Trait for executing system commands
/// Allows mocking of shell commands in tests
pub trait CommandExecutor: Send + Sync {
    /// Execute a command and check for success
    fn execute(&self, command: &str, args: &[&str]) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>>;
    
    /// Execute a command and return stdout
    fn execute_capture(&self, command: &str, args: &[&str]) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String>> + Send + '_>>;
    
    /// Execute a command silently (suppress stdout/stderr) and check for success
    fn execute_silent(&self, command: &str, args: &[&str]) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>>;
}

/// Trait for downloading files
/// Allows mocking network requests
pub trait Downloader: Send + Sync {
    /// Download a file from URL to destination
    fn download(&self, url: &str, destination: &Path) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>>;
    
    /// Verify checksum of a file
    fn verify_checksum(&self, path: &Path, expected: &str) -> Result<bool>;
}

/// Trait for converting shell commands to internal logic where possible
pub trait Extractor: Send + Sync {
    /// Extract archive to destination
    fn extract(&self, archive: &Path, destination: &Path) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>>;
}

// --- Default Implementations ---

pub struct RealCommandExecutor;

impl CommandExecutor for RealCommandExecutor {
    fn execute(&self, command: &str, args: &[&str]) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>> {
        let command = command.to_string();
        let args = args.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        
        Box::pin(async move {
            use tokio::process::Command;
            
            let status = Command::new(&command)
                .args(&args)
                .status()
                .await
                .map_err(|e| crate::core::errors::IiError::IoError(e))?;
                
            if !status.success() {
                return Err(crate::core::errors::IiError::CommandFailed(format!("{} exited with {}", command, status)));
            }
            Ok(())
        })
    }

    fn execute_capture(&self, command: &str, args: &[&str]) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String>> + Send + '_>> {
        let command = command.to_string();
        let args = args.iter().map(|s| s.to_string()).collect::<Vec<_>>();

        Box::pin(async move {
            use tokio::process::Command;
            
            let output = Command::new(&command)
                .args(&args)
                .output()
                .await
                .map_err(|e| crate::core::errors::IiError::IoError(e))?;
                
            if !output.status.success() {
                 let stderr = String::from_utf8_lossy(&output.stderr);
                 return Err(crate::core::errors::IiError::CommandFailed(format!("{} failed: {}", command, stderr)));
            }
            
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        })
    }

    fn execute_silent(&self, command: &str, args: &[&str]) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>> {
        let command = command.to_string();
        let args = args.iter().map(|s| s.to_string()).collect::<Vec<_>>();

        Box::pin(async move {
            use tokio::process::Command;
            use std::process::Stdio;
            
            let output = Command::new(&command)
                .args(&args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .await
                .map_err(|e| crate::core::errors::IiError::IoError(e))?;
                
            if !output.status.success() {
                // On error, show the stderr for debugging
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(crate::core::errors::IiError::CommandFailed(format!("{} failed: {}", command, stderr)));
            }
            Ok(())
        })
    }
}

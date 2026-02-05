use std::io;
use std::process::Command;

use crate::distro::{Distro, PackageManager};
use crate::error::{IiError, Result};
use crate::loading::{LoadingAnimation, LoadingAnimator};

/// Hardcoded list of supported package managers
const SUPPORTED_PACKAGE_MANAGERS: &[&str] = &[
    "apt", "apt-get", "dnf", "yum", "pacman", "zypper", "apk", "flatpak", "snap",
];

/// Validate a package name to prevent injection attacks
fn validate_package_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(IiError::InvalidPackageName(
            "Package name cannot be empty".to_string(),
        ));
    }

    // Allow alphanumeric characters, hyphens, underscores, plus signs, and periods
    // These are common in package names across different package managers
    // Block all other characters to prevent shell injection attacks
    for c in name.chars() {
        if !c.is_alphanumeric() && c != '-' && c != '_' && c != '+' && c != '.' {
            return Err(IiError::InvalidPackageName(format!(
                "Invalid character '{}' in package name '{}'",
                c, name
            )));
        }
    }

    // Check for suspicious patterns that might indicate injection attempts
    // Block '..' to prevent directory escape attempts (path traversal)
    // Block '/' to prevent path traversal attacks
    // Block '\\' to prevent Windows path traversal
    if name.contains("..") || name.starts_with('/') || name.contains('\\') {
        return Err(IiError::InvalidPackageName(format!(
            "Suspicious pattern in package name '{}'",
            name
        )));
    }

    // Additional check for path traversal patterns like "../" or "./"
    // These patterns could be used to escape the intended directory structure
    if name.contains("../") || name.contains("./") {
        return Err(IiError::InvalidPackageName(format!(
            "Path traversal pattern detected in package name '{}'",
            name
        )));
    }

    Ok(())
}

/// Executor for package manager operations
#[derive(Debug, Clone)]
pub struct PackageManagerExecutor {
    pm: PackageManager,
    sudo: bool,
    animation: LoadingAnimation,
    dry_run: bool,
    allowed_commands: Option<Vec<String>>, // None = allow all commands
}

impl PackageManagerExecutor {
    /// Create a new executor for the detected package manager
    pub fn new() -> Result<Self> {
        let distro = Distro::detect()?;
        let pm = distro.package_manager();

        let pm_name = match &pm {
            PackageManager::Pacman => "pacman",
            PackageManager::Apt => "apt",
            PackageManager::Dnf => "dnf",
            PackageManager::Zypper => "zypper",
            PackageManager::Apk => "apk",
        };

        // Validate against hardcoded whitelist
        if !SUPPORTED_PACKAGE_MANAGERS.contains(&pm_name) {
            return Err(IiError::PackageManagerNotFound(format!(
                "Package manager '{}' is not supported",
                pm_name
            )));
        }

        Ok(Self {
            pm,
            sudo: false,
            animation: LoadingAnimation::Random,
            dry_run: false,
            allowed_commands: None, // None = allow all commands (backward compatibility)
        })
    }

    /// Create a new executor for a specific package manager
    pub fn with_pm(pm: PackageManager) -> Self {
        PackageManagerExecutor::with_defaults(pm, false, LoadingAnimation::Random, false)
    }

    /// Convenience constructor with defaults
    pub fn with_defaults(
        pm: PackageManager,
        sudo: bool,
        animation: LoadingAnimation,
        dry_run: bool,
    ) -> Self {
        Self {
            pm,
            sudo,
            animation,
            dry_run,
            allowed_commands: None, // None = allow all commands (backward compatibility)
        }
    }

    /// Enable sudo for operations
    pub fn with_sudo(mut self) -> Self {
        self.sudo = true;
        self
    }

    /// Disable sudo for operations
    pub fn without_sudo(mut self) -> Self {
        self.sudo = false;
        self
    }

    /// Set the loading animation type
    pub fn with_animation(mut self, animation: LoadingAnimation) -> Self {
        self.animation = animation;
        self
    }

    /// Enable dry run mode
    pub fn with_dry_run(mut self) -> Self {
        self.dry_run = true;
        self
    }

    /// Set the list of allowed commands for command sandboxing
    /// If None or empty, all commands are allowed (backward compatibility)
    pub fn with_allowed_commands(mut self, commands: Option<Vec<String>>) -> Self {
        self.allowed_commands = commands;
        self
    }

    /// Validate that a package argument doesn't contain path traversal sequences
    /// or absolute paths to prevent execution outside package management scope
    fn validate_package_arg(arg: &str) -> Result<()> {
        // Block path traversal - the only real risk with Command::new() execution
        if arg.contains("..") {
            return Err(IiError::CommandFailed(format!(
                "Argument contains path traversal sequence '..': {}",
                arg
            )));
        }

        // Block absolute paths to prevent execution outside package management scope
        if arg.starts_with('/') {
            return Err(IiError::CommandFailed(format!(
                "Absolute paths not allowed: {}",
                arg
            )));
        }

        Ok(())
    }

    /// Execute a command and return the result
    fn execute_command(&self, args: &[String]) -> Result<()> {
        let cmd_args: Vec<&str> = args.iter().map(|s| s.as_str()).collect();

        // Validate that we have at least one command
        if cmd_args.is_empty() {
            return Err(IiError::CommandFailed("No command specified".to_string()));
        }

        // Check for dry run mode
        if self.dry_run {
            let cmd_str = cmd_args.join(" ");
            println!("Dry run: {}", cmd_str);
            return Ok(());
        }

        // Check against allowed_commands list if configured
        // If None or empty, allow all commands (backward compatibility)
        if let Some(ref allowed) = self.allowed_commands {
            if !allowed.is_empty() {
                let cmd_name = cmd_args[0];
                if !allowed.contains(&cmd_name.to_string()) {
                    return Err(IiError::CommandNotAllowed(cmd_name.to_string()));
                }
            }
        }

        // Validate that the command binary is an expected package manager
        const VALID_PACKAGE_MANAGERS: &[&str] = &[
            "apt", "apt-get", "dnf", "yum", "pacman", "zypper", "apk", "flatpak", "snap",
        ];
        if !VALID_PACKAGE_MANAGERS.contains(&cmd_args[0]) {
            return Err(IiError::CommandFailed(format!(
                "Invalid command binary: '{}'. Only package manager commands are allowed.",
                cmd_args[0]
            )));
        }

        // Validate all arguments for safety
        for (i, arg) in cmd_args.iter().enumerate() {
            // Skip the command binary itself (index 0)
            if i == 0 {
                continue;
            }
            // Validate each argument
            Self::validate_package_arg(arg)?;
        }

        let output = if self.sudo {
            // Check if sudo is available
            if !self.command_exists("sudo") {
                return Err(IiError::SudoExecutionFailed(
                    "sudo command not found".to_string(),
                ));
            }
            Command::new("sudo").args(&cmd_args).output().map_err(|e| {
                IiError::SudoExecutionFailed(format!(
                    "Failed to execute sudo {}: {}",
                    cmd_args.join(" "),
                    e
                ))
            })?
        } else {
            Command::new(&cmd_args[0])
                .args(&cmd_args[1..])
                .output()
                .map_err(|e| {
                    IiError::CommandFailed(format!(
                        "Failed to execute '{}': {}",
                        cmd_args.join(" "),
                        e
                    ))
                })?
        };

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let error_msg = if stderr.trim().is_empty() {
                format!(
                    "Command '{}' failed with exit code {}. Output: {}",
                    cmd_args.join(" "),
                    output.status,
                    stdout.trim()
                )
            } else {
                format!(
                    "Command '{}' failed with exit code {}. Stderr: {}",
                    cmd_args.join(" "),
                    output.status,
                    stderr.trim()
                )
            };
            return Err(IiError::PackageOperationFailed(error_msg));
        }

        Ok(())
    }

    /// Check if a command exists
    fn command_exists(&self, cmd: &str) -> bool {
        Command::new("which")
            .arg(cmd)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Show a loading animation for the specified duration
    fn show_loading(&self, message: &str, duration: u64) {
        let animator = LoadingAnimator::new(self.animation);
        let mut stdout = io::stdout();
        animator.show(&mut stdout, message, duration);
    }

    /// Install packages
    pub fn install(&self, packages: &[String]) -> Result<()> {
        // Validate all package names before execution
        for pkg in packages {
            validate_package_name(pkg)?;
        }

        let args: Vec<&str> = packages.iter().map(|s| s.as_str()).collect();
        let args = self.pm.install_command(&args);
        self.show_loading(&format!("Installing {} package(s)...", packages.len()), 2);
        self.execute_command(&args)
    }

    /// Remove packages
    pub fn remove(&self, packages: &[String]) -> Result<()> {
        // Validate all package names before execution
        for pkg in packages {
            validate_package_name(pkg)?;
        }

        let args: Vec<&str> = packages.iter().map(|s| s.as_str()).collect();
        let args = self.pm.remove_command(&args);
        self.show_loading(&format!("Removing {} package(s)...", packages.len()), 2);
        self.execute_command(&args)
    }

    /// Purge packages (remove including configuration files)
    pub fn purge(&self, packages: &[String]) -> Result<()> {
        // Validate all package names before execution
        for pkg in packages {
            validate_package_name(pkg)?;
        }

        let args: Vec<&str> = packages.iter().map(|s| s.as_str()).collect();
        let args = self.pm.purge_command(&args);
        self.show_loading(&format!("Purging {} package(s)...", packages.len()), 2);
        self.execute_command(&args)
    }

    /// Update package lists
    pub fn refresh(&self) -> Result<()> {
        let args = self.pm.refresh_command();
        self.show_loading("Refreshing package cache...", 3);
        self.execute_command(&args)
    }

    /// Update all packages
    pub fn update(&self) -> Result<()> {
        let args = self.pm.update_command();
        self.show_loading("Updating package lists...", 3);
        self.execute_command(&args)
    }

    /// Upgrade all packages
    pub fn upgrade(&self) -> Result<()> {
        let args = self.pm.upgrade_command();
        self.show_loading("Upgrading packages...", 5);
        self.execute_command(&args)
    }

    /// Check if a package is installed
    pub fn check_installed(&self, package: &str) -> Result<bool> {
        let args = self.pm.check_installed_command(package);

        // Never use sudo for query operations - they don't require elevated privileges
        // This prevents hangs in non-interactive environments
        let output = Command::new(&args[0])
            .args(&args[1..])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .output()
            .map_err(|e| IiError::CommandFailed(e.to_string()))?;

        let is_installed = output.status.success();

        // Log dry run message without modifying system state
        if self.dry_run {
            println!(
                "[DRY RUN] Would check if package '{}' is installed: {}",
                package,
                if is_installed {
                    "installed"
                } else {
                    "not installed"
                }
            );
        }

        Ok(is_installed)
    }

    /// Search for a package
    pub fn search(&self, package: &str) -> Result<bool> {
        let search_cmd = match self.pm {
            PackageManager::Apt => vec![
                "apt-cache".to_string(),
                "search".to_string(),
                package.to_string(),
            ],
            PackageManager::Dnf => {
                vec!["dnf".to_string(), "search".to_string(), package.to_string()]
            }
            PackageManager::Pacman => {
                vec!["pacman".to_string(), "-Ss".to_string(), package.to_string()]
            }
            PackageManager::Zypper => vec![
                "zypper".to_string(),
                "search".to_string(),
                package.to_string(),
            ],
            PackageManager::Apk => {
                vec!["apk".to_string(), "search".to_string(), package.to_string()]
            }
        };

        let output = Command::new(&search_cmd[0])
            .args(&search_cmd[1..])
            .output()
            .map_err(|e| IiError::CommandFailed(e.to_string()))?;

        Ok(output.status.success() && !output.stdout.is_empty())
    }

    /// Install Flatpak with user/system mode
    pub fn install_flatpak(&self, package: &str, user_mode: bool) -> Result<()> {
        let mut args = vec!["flatpak".to_string(), "install".to_string()];
        if user_mode {
            args.push("--user".to_string());
        }
        args.push("-y".to_string());
        args.push(
            package
                .strip_prefix("flatpak:")
                .unwrap_or(package)
                .to_string(),
        );

        self.show_loading(&format!("Installing Flatpak package {}...", package), 2);
        self.execute_command(&args)
    }

    /// Install AppImage to specified path
    pub fn install_appimage(&self, package: &str, install_path: &str) -> Result<()> {
        // Validate package name
        validate_package_name(package)?;

        // Expand ~ to home directory
        let expanded_path = if install_path.starts_with("~/") {
            if let Some(home) = std::env::var_os("HOME") {
                let home_path = std::path::PathBuf::from(home);
                home_path
                    .join(&install_path[2..])
                    .to_string_lossy()
                    .to_string()
            } else {
                install_path.to_string()
            }
        } else {
            install_path.to_string()
        };

        // Create install directory if it doesn't exist
        std::fs::create_dir_all(&expanded_path).map_err(|e| IiError::IoError(e))?;

        // For now, just show a message - actual AppImage installation would require
        // downloading the AppImage, making it executable, and creating a desktop entry
        self.show_loading(
            &format!("Installing AppImage {} to {}...", package, expanded_path),
            2,
        );

        // TODO: Implement actual AppImage installation logic:
        // 1. Download the AppImage if it's a URL
        // 2. Copy to install path
        // 3. Make executable (chmod +x)
        // 4. Create desktop entry in ~/.local/share/applications

        if self.dry_run {
            println!(
                "[DRY RUN] Would install AppImage '{}' to '{}'",
                package, expanded_path
            );
            return Ok(());
        }

        // For now, return an error indicating this is not fully implemented
        Err(IiError::PackageOperationFailed(
            "AppImage installation is not fully implemented yet. This is a future feature."
                .to_string(),
        ))
    }

    /// Install tarball to specified path
    pub fn install_tarball(&self, package: &str, install_path: &str) -> Result<()> {
        // Validate package name
        validate_package_name(package)?;

        // Expand ~ to home directory
        let expanded_path = if install_path.starts_with("~/") {
            if let Some(home) = std::env::var_os("HOME") {
                let home_path = std::path::PathBuf::from(home);
                home_path
                    .join(&install_path[2..])
                    .to_string_lossy()
                    .to_string()
            } else {
                install_path.to_string()
            }
        } else {
            install_path.to_string()
        };

        // Create install directory if it doesn't exist
        std::fs::create_dir_all(&expanded_path).map_err(|e| IiError::IoError(e))?;

        self.show_loading(
            &format!("Installing tarball {} to {}...", package, expanded_path),
            2,
        );

        if self.dry_run {
            println!(
                "[DRY RUN] Would install tarball '{}' to '{}'",
                package, expanded_path
            );
            return Ok(());
        }

        // Determine if package is a URL or local file
        let tarball_path = if package.starts_with("http://") || package.starts_with("https://") {
            // Download the tarball to a temporary location
            let temp_dir = tempfile::TempDir::new().map_err(|e| IiError::IoError(e))?;
            let filename = package.split('/').last().unwrap_or("package.tar.gz");
            let tarball_file = temp_dir.path().join(filename);

            // Use async download - need to spawn a blocking task
            let url = package.to_string();
            let dest = tarball_file.clone();
            tokio::task::block_in_place(|| {
                tokio::runtime::Handle::current().block_on(async {
                    let mut downloader = crate::download::Downloader::new();
                    downloader.download(&url, &dest).await
                })
            })?;

            tarball_file.to_string_lossy().to_string()
        } else {
            // Use local file path
            package.to_string()
        };

        // Extract the tarball using native Rust libraries (safer, cross-platform)
        let tar_path = std::path::Path::new(&tarball_path);
        let file = std::fs::File::open(tar_path).map_err(|e| IiError::IoError(e))?;
        
        // Handle decompression based on extension (basic auto-detection)
        let decoder: Box<dyn std::io::Read> = if tarball_path.ends_with(".gz") || tarball_path.ends_with(".tgz") {
            Box::new(flate2::read::GzDecoder::new(file))
        } else if tarball_path.ends_with(".xz") {
            Box::new(xz2::read::XzDecoder::new(file))
        } else if tarball_path.ends_with(".bz2") {
            Box::new(bzip2::read::BzDecoder::new(file))
        } else {
            Box::new(file)
        };

        let mut archive = tar::Archive::new(decoder);
        
        // Unpack to target directory
        // The tar crate automatically sanitizes paths (stripping relative components like ..)
        // preventing directory traversal attacks.
        archive.unpack(&expanded_path).map_err(|e| IiError::PackageOperationFailed(format!(
            "Failed to extract tarball via native library: {}",
            e
        )))?;

        // Handle post-installation: look for binaries and add to PATH if needed
        // This is a basic implementation - could be enhanced with more sophisticated handling
        if let Ok(entries) = std::fs::read_dir(&expanded_path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    // Check if it's an executable binary
                    if let Ok(metadata) = std::fs::metadata(&path) {
                        use std::os::unix::fs::PermissionsExt;
                        if metadata.permissions().mode() & 0o111 != 0 {
                            // File is executable, could add to PATH or create symlinks
                            tracing::debug!("Found executable: {:?}", path);
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Install cross-distro package to specified path
    pub fn install_cross_distro(&self, package: &str, install_path: &str) -> Result<()> {
        // Validate package name
        validate_package_name(package)?;

        // Expand ~ to home directory
        let expanded_path = if install_path.starts_with("~/") {
            if let Some(home) = std::env::var_os("HOME") {
                let home_path = std::path::PathBuf::from(home);
                home_path
                    .join(&install_path[2..])
                    .to_string_lossy()
                    .to_string()
            } else {
                install_path.to_string()
            }
        } else {
            install_path.to_string()
        };

        // Create install directory if it doesn't exist
        std::fs::create_dir_all(&expanded_path).map_err(|e| IiError::IoError(e))?;

        self.show_loading(
            &format!(
                "Installing cross-distro package {} to {}...",
                package, expanded_path
            ),
            2,
        );

        // TODO: Implement actual cross-distro installation logic:
        // 1. Detect package type (deb, rpm, etc.)
        // 2. Use appropriate tools (alien, etc.) to convert/install
        // 3. Handle dependencies

        if self.dry_run {
            println!(
                "[DRY RUN] Would install cross-distro package '{}' to '{}'",
                package, expanded_path
            );
            return Ok(());
        }

        // For now, return an error indicating this is not fully implemented
        Err(IiError::PackageOperationFailed(
            "Cross-distro package installation is not fully implemented yet".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_package_manager_executor_creation() {
        let executor = PackageManagerExecutor::with_pm(PackageManager::Apt);
        assert_eq!(executor.pm, PackageManager::Apt);
        assert!(!executor.sudo);
    }

    #[test]
    fn test_sudo_flag() {
        let executor = PackageManagerExecutor::with_pm(PackageManager::Pacman).with_sudo();
        assert!(executor.sudo);
    }

    #[test]
    fn test_validate_package_name_valid() {
        // Valid package names
        assert!(validate_package_name("package").is_ok());
        assert!(validate_package_name("package-name").is_ok());
        assert!(validate_package_name("package_name").is_ok());
        assert!(validate_package_name("package.name").is_ok());
        assert!(validate_package_name("package+name").is_ok());
        assert!(validate_package_name("Package-123").is_ok());
        assert!(validate_package_name("package-1.2.3").is_ok());
    }

    #[test]
    fn test_validate_package_name_invalid() {
        // Invalid package names
        assert!(validate_package_name("").is_err());
        assert!(validate_package_name("package name").is_err()); // space
        assert!(validate_package_name("package@name").is_err()); // @ not allowed
        assert!(validate_package_name("package#name").is_err()); // # not allowed
        assert!(validate_package_name("package$name").is_err()); // $ not allowed
        assert!(validate_package_name("package%name").is_err()); // % not allowed
        assert!(validate_package_name("package/name").is_err()); // / not allowed
        assert!(validate_package_name("package\\name").is_err()); // \ not allowed
        assert!(validate_package_name("package..name").is_err()); // .. suspicious
        assert!(validate_package_name("/package").is_err()); // starts with /
    }
}

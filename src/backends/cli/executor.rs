//! Package manager executor (CLI-based)
//!
//! This module provides the PackageManagerExecutor implementation for CLI-based
//! package manager execution.

#![cfg(feature = "cli")]

use std::io;

use crate::core::errors::{IiError, Result};
use crate::core::IoResultExt;
use crate::infra::path::expand_tilde;
use crate::infra::progress::animations::{LoadingAnimation, LoadingAnimator};
use crate::infra::temp::create_temp_dir;
use crate::security::Security;
use crate::traits::{CommandExecutor, RealCommandExecutor};
use crate::validation::InputValidator;

// Import from shared detect module
use crate::backends::cli::detect::PackageManager;

#[cfg(feature = "output-capture")]
use crate::app::common::OutputFormatter;

#[cfg(feature = "output-capture")]
use crate::backends::cli::output_capture::get_parser;

/// Hardcoded list of supported package managers
const SUPPORTED_PACKAGE_MANAGERS: &[&str] = &[
    "apt", "apt-get", "dnf", "yum", "pacman", "zypper", "apk", "flatpak", "snap",
];

const MAX_CAPTURED_STDERR_BYTES: usize = 16 * 1024;

/// Forward package-manager diagnostics while retaining their tail for an
/// actionable failure report. Keeping a bounded tail avoids retaining an
/// unbounded log from a failed package-manager command.
async fn forward_and_capture_stderr(mut stderr: tokio::process::ChildStderr) -> io::Result<String> {
    use std::collections::VecDeque;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let mut buffer = [0_u8; 4096];
    let mut captured = VecDeque::with_capacity(MAX_CAPTURED_STDERR_BYTES);
    let mut parent_stderr = tokio::io::stderr();

    loop {
        let count = stderr.read(&mut buffer).await?;
        if count == 0 {
            break;
        }

        parent_stderr.write_all(&buffer[..count]).await?;
        for byte in &buffer[..count] {
            if captured.len() == MAX_CAPTURED_STDERR_BYTES {
                captured.pop_front();
            }
            captured.push_back(*byte);
        }
    }
    parent_stderr.flush().await?;

    Ok(String::from_utf8_lossy(captured.make_contiguous())
        .trim()
        .to_string())
}

fn command_failure_message(command: &str, status: impl std::fmt::Display, stderr: &str) -> String {
    let context = format!("{command} exited with {status}");
    if stderr.is_empty() {
        context
    } else {
        format!("{context}\n{stderr}")
    }
}

/// Validate a package name using strict rules
fn validate_package_name(name: &str) -> Result<()> {
    InputValidator::validate_package_name(name)
}

/// Strip flatpak prefix from package name (flatpak:, fpk:)
fn strip_flatpak_prefix(package: &str) -> &str {
    package
        .strip_prefix("flatpak:")
        .or_else(|| package.strip_prefix("fpk:"))
        .unwrap_or(package)
}

/// Strip appimage prefix from package name (appi:, appimage:, app:)
fn strip_appimage_prefix(package: &str) -> &str {
    package
        .strip_prefix("appi:")
        .or_else(|| package.strip_prefix("appimage:"))
        .or_else(|| package.strip_prefix("app:"))
        .unwrap_or(package)
}

/// Executor for package manager operations
pub struct PackageManagerExecutor {
    pm: PackageManager,
    sudo: bool,
    /// When true, pass -y/--noconfirm to the native package manager (ii `-y`).
    auto_yes: bool,
    animation: LoadingAnimation,
    dry_run: bool,
    silent: bool,
    allowed_commands: Option<Vec<String>>, // None = allow all commands
    executor: std::sync::Arc<dyn CommandExecutor>,
    config: crate::config::Config,
}

// Implement Clone manually because Arc<dyn Trait> works fine with Clone,
// but the struct derivation might be confused or we just want explicit control.
impl Clone for PackageManagerExecutor {
    fn clone(&self) -> Self {
        Self {
            pm: self.pm.clone(),
            sudo: self.sudo,
            auto_yes: self.auto_yes,
            animation: self.animation,
            dry_run: self.dry_run,
            silent: self.silent,
            allowed_commands: self.allowed_commands.clone(),
            executor: self.executor.clone(),
            config: self.config.clone(),
        }
    }
}

impl std::fmt::Debug for PackageManagerExecutor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PackageManagerExecutor")
            .field("pm", &self.pm)
            .field("sudo", &self.sudo)
            .field("animation", &self.animation)
            .field("dry_run", &self.dry_run)
            .field("silent", &self.silent)
            .field("allowed_commands", &self.allowed_commands)
            .field("config", &self.config)
            // rate_limiter doesn't implement Debug smoothly without noise, skipped or just exist check
            .finish()
    }
}

impl PackageManagerExecutor {
    pub fn new(config: &crate::config::Config) -> Result<Self> {
        let distro = crate::backends::cli::detect::Distro::detect()?;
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
            auto_yes: false,
            animation: LoadingAnimation::Random,
            dry_run: false,
            silent: false,
            allowed_commands: None, // None = allow all commands (backward compatibility)
            executor: std::sync::Arc::new(RealCommandExecutor),
            config: config.clone(),
        })
    }

    /// Create a new executor for a specific package manager
    pub fn with_pm(pm: PackageManager, config: &crate::config::Config) -> Self {
        PackageManagerExecutor::with_defaults(pm, false, LoadingAnimation::Random, false, config)
    }

    /// Convenience constructor with defaults
    pub fn with_defaults(
        pm: PackageManager,
        sudo: bool,
        animation: LoadingAnimation,
        dry_run: bool,
        config: &crate::config::Config,
    ) -> Self {
        Self {
            pm,
            sudo,
            auto_yes: false,
            animation,
            dry_run,
            silent: false,
            allowed_commands: None, // None = allow all commands (backward compatibility)
            executor: std::sync::Arc::new(RealCommandExecutor),
            config: config.clone(),
        }
    }

    // ... enable sudo/dry-run ...

    // ... execute_command ...

    /// Install tarball to specified path using Transaction
    pub async fn install_tarball(
        &self,
        package: &str,
        install_path: &str,
    ) -> Result<Option<crate::infra::verification::Provenance>> {
        use crate::core::transaction::{Transaction, TransactionStep};
        use crate::worker::Worker;
        use std::path::PathBuf;

        // URLs and local archive paths are not package names.
        if package.starts_with("http://") || package.starts_with("https://") {
            crate::infra::download::validate_download_url(package)?;
        }

        // Expand ~ to home directory
        let expanded_path = expand_tilde(install_path);

        let target_dir = PathBuf::from(&expanded_path);

        self.show_loading(
            &format!("Installing tarball {} to {}...", package, expanded_path),
            2,
        );

        if self.dry_run {
            tracing::info!(
                "[DRY RUN] Would install tarball '{}' to '{}'",
                package,
                expanded_path
            );
            return Ok(None);
        }

        let is_remote = package.starts_with("http://") || package.starts_with("https://");
        let checksum = if is_remote {
            self.config.verification.expected(package, None)?
        } else {
            None
        };
        let download_dir = if is_remote {
            Some(create_temp_dir()?)
        } else {
            None
        };

        // Initialize transaction
        let tx_id = format!(
            "install-tarball-{}",
            crate::infra::random::random_uuid_v4()?
        );
        let mut tx = Transaction::new(&tx_id, &self.config.journal_dir)?;

        // Create install directory if it doesn't exist (and log it)
        if !target_dir.exists() {
            std::fs::create_dir_all(&target_dir).map_err(IiError::IoError)?;
            tx.add_step(TransactionStep::CreateDir {
                path: target_dir.clone(),
            })?;
        }

        // Determine if package is a URL or local file
        let tarball_path = if let Some(temp_dir) = &download_dir {
            // Download the tarball to a temporary location
            let filename = package.split('/').next_back().unwrap_or("package.tar.gz");
            crate::infra::verification::validate_asset_name(filename)?;
            let tarball_file = temp_dir.path().join(filename);

            // Use async download
            let url = package.to_string();
            let dest = tarball_file.clone();

            // Log download step BEFORE downloading
            tx.add_step(TransactionStep::Download {
                url: url.clone(),
                target: dest.clone(),
            })?;

            if Security::is_root() {
                // PRIVILEGE SEPARATION: Delegate download to unprivileged worker.
                // Downloads must not run as root to prevent:
                // - Writing to sensitive system locations
                // - Privilege escalation via malicious downloads
                // The worker verifies it's not root before executing.
                Worker::spawn_download(
                    &url,
                    &dest,
                    checksum.as_deref(),
                    &self.config.worker_user,
                    temp_dir.path(),
                )?;
            } else {
                // Not root: safe to download directly
                let mut downloader = crate::infra::download::Downloader::new()
                    .with_rate_limiter(self.config.rate_limiter.clone());
                if let Err(e) = crate::infra::verification::download(
                    &mut downloader,
                    &url,
                    &dest,
                    checksum.as_deref(),
                )
                .await
                {
                    tx.rollback()?;
                    return Err(e);
                }
            }

            tarball_file.to_string_lossy().to_string()
        } else {
            package.to_string()
        };

        let provenance = if is_remote {
            let pin = crate::infra::verification::verify_download(
                &self.config,
                package,
                std::path::Path::new(&tarball_path),
                false,
            )
            .await?;
            Some(crate::infra::verification::Provenance::from_file(
                std::path::Path::new(&tarball_path),
                checksum.as_deref(),
                pin,
            )?)
        } else {
            None
        };
        // Extraction
        let tar_path_str = tarball_path.clone();

        let extract_temp = create_temp_dir()?;
        let extract_temp_path = extract_temp.path().to_path_buf();

        if Security::is_root() {
            // PRIVILEGE SEPARATION: Delegate extraction to unprivileged worker.
            // Archive extraction must not run as root to prevent:
            // - Malicious archives placing files in sensitive locations
            // - Setuid binaries, cron jobs, or systemd services being installed
            // The worker verifies it's not root before executing.
            Worker::spawn_extract(
                &PathBuf::from(&tar_path_str),
                &extract_temp_path,
                &self.config.worker_user,
                extract_temp.path(),
            )?;
        } else {
            // Extract the tarball using native Rust libraries (safer, cross-platform)
            // This is CPU bound/blocking io, so we spawn blocking
            let tar_path_str_clone = tar_path_str.clone();

            let extract_temp_path = extract_temp_path.clone();
            tokio::task::spawn_blocking(move || {
                crate::infra::safe_extract::extract(
                    std::path::Path::new(&tar_path_str_clone),
                    &extract_temp_path,
                    &crate::infra::safe_extract::ExtractPolicy::default(),
                )
            })
            .await
            .map_err(|e| IiError::Unknown(e.to_string()))??;
        }

        crate::infra::verification::verify_file(
            std::path::Path::new(&tarball_path),
            checksum.as_deref(),
        )?;

        // After privilege-dropped extraction, files are owned by the worker user (e.g., "nobody").
        // Since this is a system install running as root, we need to chown the extracted
        // files back to root so they have proper system ownership before moving to the target.
        if Security::is_root() {
            Security::fix_dir_ownership(&extract_temp_path, "root")?;
        }

        let read_dir_opts = std::fs::read_dir(&extract_temp_path).to_io_result()?;

        for entry in read_dir_opts {
            let entry = entry.to_io_result()?;
            let src_path = entry.path();
            let file_name = entry.file_name();
            let dest_path = target_dir.join(&file_name);

            if dest_path.exists() || dest_path.symlink_metadata().is_ok() {
                let backup_path = target_dir.join(format!(
                    ".ii-backup-{}-{}",
                    tx_id,
                    file_name.to_string_lossy()
                ));
                if let Err(error) = tx.backup_existing(&dest_path, &backup_path) {
                    let _ = tx.rollback();
                    return Err(error);
                }
            }

            // Write the move before it occurs so recovery can remove a
            // partially installed target after an interrupted process.
            if let Err(error) = tx.move_path(&src_path, &dest_path) {
                let _ = tx.rollback();
                return Err(error);
            }
        }

        // Commit transaction
        tx.commit()?;

        Ok(provenance)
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

    /// Pass non-interactive flags to the native package manager (`-y` / `--noconfirm`).
    pub fn with_auto_yes(mut self, auto_yes: bool) -> Self {
        self.auto_yes = auto_yes;
        self
    }

    /// Enable silent mode (suppress stdout/stderr)
    pub fn with_silent(mut self) -> Self {
        self.silent = true;
        self
    }

    /// Set the list of allowed commands for command sandboxing
    /// If None or empty, all commands are allowed (backward compatibility)
    pub fn with_allowed_commands(mut self, commands: Option<Vec<String>>) -> Self {
        self.allowed_commands = commands;
        self
    }

    /// Inject a custom executor for testing
    pub fn with_executor(mut self, executor: std::sync::Arc<dyn CommandExecutor>) -> Self {
        self.executor = executor;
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
    ///
    /// # Privilege Handling
    ///
    /// When `self.sudo = true`, sudo is prepended before the command:
    /// - Validation: `cmd_args[0]` is validated (e.g., "apt"), NOT "sudo"
    /// - Execution: `sudo apt install pkg`
    ///
    /// The "sudo" string in `VALID_PACKAGE_MANAGERS` is for the case where
    /// sudo itself is the command being executed (not the common case).
    ///
    /// # Security
    ///
    /// - Only whitelisted package manager commands are allowed
    /// - All arguments are validated for path traversal and injection
    /// - Permission errors are detected and reported with helpful suggestions
    async fn execute_command(&self, args: &[String]) -> Result<()> {
        let cmd_args: Vec<&str> = args.iter().map(|s| s.as_str()).collect();

        // Validate that we have at least one command
        if cmd_args.is_empty() {
            return Err(IiError::CommandFailed("No command specified".to_string()));
        }

        // Check for dry run mode
        if self.dry_run {
            let cmd_str = cmd_args.join(" ");
            tracing::info!("Dry run: {}", cmd_str);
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

        // Validate that the command binary is an expected package manager.
        // "sudo" is included in this list for the case where sudo itself
        // is the command being executed, but normally when self.sudo=true,
        // the first arg is the actual package manager (e.g., "apt").
        const VALID_PACKAGE_MANAGERS: &[&str] = &[
            "apt", "apt-get", "dnf", "yum", "pacman", "zypper", "apk", "flatpak", "snap", "sudo",
        ];

        // Validate all arguments for safety (package names mostly)
        for (i, arg) in cmd_args.iter().enumerate() {
            // Skip the command binary itself (index 0) if it's in our allowlist
            if i == 0 {
                if !VALID_PACKAGE_MANAGERS.contains(arg) {
                    return Err(IiError::CommandFailed(format!(
                        "Invalid command binary: '{}'. Only package manager commands are allowed.",
                        arg
                    )));
                }
                continue;
            }
            // Validate each argument for path traversal and injection
            Self::validate_package_arg(arg)?;
        }

        // When ii `-y` / `--no-confirm` is set, run the PM non-interactively:
        // null stdin + env so dnf5/apt cannot block on a hidden "Is this ok?" prompt.
        if self.auto_yes && !self.silent {
            return self.execute_noninteractive(&cmd_args).await;
        }

        if self.sudo {
            // Check if sudo is available
            if !self.command_exists("sudo").await {
                return Err(IiError::SudoExecutionFailed(
                    "sudo command not found".to_string(),
                ));
            }

            // Reconstruct args with sudo
            let mut sudo_args = vec!["sudo"];
            sudo_args.extend(cmd_args);

            // Execute: sudo <cmd> <args>
            if self.silent {
                self.executor.execute_silent("sudo", &sudo_args[1..]).await
            } else {
                self.executor.execute("sudo", &sudo_args[1..]).await
            }
        } else {
            // Execute without sudo - if it fails due to permissions, show helpful error
            let result = if self.silent {
                self.executor
                    .execute_silent(cmd_args[0], &cmd_args[1..])
                    .await
            } else {
                self.executor.execute(cmd_args[0], &cmd_args[1..]).await
            };

            result
        }
    }

    /// Run a package-manager command with no interactive input path.
    ///
    /// Used when `auto_yes` is set so a missing or ignored `-y` cannot leave
    /// dnf/apt blocked on a prompt with no visible output (common under
    /// Docker with null stdin).
    async fn execute_noninteractive(&self, cmd_args: &[&str]) -> Result<()> {
        use std::process::Stdio;
        use tokio::process::Command;

        tracing::info!("PM noninteractive: {}", cmd_args.join(" "));

        let mut command = if self.sudo {
            if !self.command_exists("sudo").await {
                return Err(IiError::SudoExecutionFailed(
                    "sudo command not found".to_string(),
                ));
            }
            let mut c = Command::new("sudo");
            c.args(cmd_args);
            c
        } else {
            let mut c = Command::new(cmd_args[0]);
            if cmd_args.len() > 1 {
                c.args(&cmd_args[1..]);
            }
            c
        };

        // Force non-interactive PM behavior even if flags were ignored.
        // Package managers often enable their download meters only on a TTY.
        // Keep stderr attached in interactive sessions so they can detect it.
        let interactive_stderr = crate::infra::terminal::progress_enabled()
            && std::io::IsTerminal::is_terminal(&std::io::stderr());
        command
            .env("DEBIAN_FRONTEND", "noninteractive")
            .env("DNF5_FORCE_INTERACTIVE", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(if interactive_stderr {
                Stdio::inherit()
            } else {
                Stdio::piped()
            });

        let mut child = command
            .spawn()
            .map_err(crate::core::errors::IiError::IoError)?;
        let stderr_task = child
            .stderr
            .take()
            .map(|stderr| tokio::spawn(forward_and_capture_stderr(stderr)));

        let status_result = child.wait().await;
        let stderr = if let Some(task) = stderr_task {
            task.await
                .map_err(|error| {
                    IiError::Unknown(format!(
                        "failed to collect package-manager error output: {error}"
                    ))
                })?
                .map_err(IiError::IoError)?
        } else {
            String::new()
        };

        let status = status_result.map_err(crate::core::errors::IiError::IoError)?;

        if !status.success() {
            if status.code() == Some(130) {
                return Err(IiError::AbortedByUser);
            }
            return Err(IiError::CommandFailed(command_failure_message(
                cmd_args[0],
                status,
                &stderr,
            )));
        }
        Ok(())
    }

    /// Check if a command exists
    async fn command_exists(&self, cmd: &str) -> bool {
        self.executor.execute_silent("which", &[cmd]).await.is_ok()
    }

    /// Show a loading animation for the specified duration
    fn show_loading(&self, message: &str, duration: u64) {
        let animator = LoadingAnimator::new(self.animation);
        let mut stdout = io::stdout();
        animator.show(&mut stdout, message, duration);
    }

    /// Show a loading animation for the specified duration without printing "Completed!"
    fn show_loading_silent(&self, message: &str, duration: u64) {
        let animator = LoadingAnimator::new(self.animation);
        let mut stdout = io::stdout();
        animator.show_silent(&mut stdout, message, duration);
    }

    /// Install packages via the native package manager.
    /// The package manager runs directly so its own output and prompts are visible.
    ///
    /// On pacman, runs a precheck (`pacman -Qu`) and upgrades any pending Arch-family
    /// keyring packages alone first when needed, then installs exactly what the user
    /// requested.
    pub async fn install(&self, packages: &[String]) -> Result<()> {
        for pkg in packages {
            validate_package_name(pkg)?;
        }

        // Use local sync DB only (no forced -Sy) to avoid partial-upgrade side effects.
        self.ensure_arch_keyring_if_needed(false).await?;

        let args: Vec<&str> = packages.iter().map(|s| s.as_str()).collect();
        let args = self.pm.install_command(&args, self.auto_yes);
        self.execute_command(&args).await
    }

    /// Install packages and return parsed output
    /// Only available when `output-capture` feature is enabled
    #[cfg(feature = "output-capture")]
    pub async fn install_with_output(&self, packages: &[String]) -> Result<String> {
        // Validate all package names before execution
        for pkg in packages {
            validate_package_name(pkg)?;
        }

        let args: Vec<&str> = packages.iter().map(|s| s.as_str()).collect();
        let args = self.pm.install_command(&args, self.auto_yes);

        if self.dry_run {
            tracing::info!("[DRY RUN] Would install packages: {}", packages.join(", "));
            return Ok("[DRY RUN]".to_string());
        }

        // Execute and capture output
        let args_str: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let output = self.execute_command_capture(&args_str).await?;

        // Parse and format output
        let parser = get_parser(&self.pm);
        let parsed = parser.parse_install(&output);
        let formatter = OutputFormatter::new();
        Ok(formatter.format_transaction(&parsed))
    }

    /// Execute command and capture output
    #[cfg(feature = "output-capture")]
    async fn execute_command_capture(&self, cmd_args: &[&str]) -> Result<String> {
        if cmd_args.is_empty() {
            return Err(IiError::CommandFailed("No command specified".to_string()));
        }

        // Check against allowed_commands list if configured
        if let Some(ref allowed) = self.allowed_commands {
            if !allowed.is_empty() {
                let cmd_name = cmd_args[0];
                if !allowed.contains(&cmd_name.to_string()) {
                    return Err(IiError::CommandNotAllowed(cmd_name.to_string()));
                }
            }
        }

        // Validate command binary
        const VALID_PACKAGE_MANAGERS: &[&str] = &[
            "apt", "apt-get", "dnf", "yum", "pacman", "zypper", "apk", "flatpak", "snap", "sudo",
        ];

        for (i, arg) in cmd_args.iter().enumerate() {
            if i == 0 {
                if !VALID_PACKAGE_MANAGERS.contains(arg) {
                    return Err(IiError::CommandFailed(format!(
                        "Invalid command binary: '{}'. Only package manager commands are allowed.",
                        arg
                    )));
                }
                continue;
            }
            Self::validate_package_arg(arg)?;
        }

        if self.sudo {
            if !self.command_exists("sudo").await {
                return Err(IiError::SudoExecutionFailed(
                    "sudo command not found".to_string(),
                ));
            }

            let mut sudo_args = vec!["sudo"];
            sudo_args.extend(cmd_args);

            self.executor.execute_capture("sudo", &sudo_args[1..]).await
        } else {
            self.executor
                .execute_capture(cmd_args[0], &cmd_args[1..])
                .await
        }
    }

    /// Remove packages via the native package manager.
    /// The package manager runs directly so its own output and prompts are visible.
    pub async fn remove(&self, packages: &[String]) -> Result<()> {
        for pkg in packages {
            validate_package_name(pkg)?;
        }

        let args: Vec<&str> = packages.iter().map(|s| s.as_str()).collect();
        let args = self.pm.remove_command(&args, self.auto_yes);
        self.execute_command(&args).await
    }

    /// Purge packages (remove including configuration files).
    /// The package manager runs directly so its own output and prompts are visible.
    pub async fn purge(&self, packages: &[String]) -> Result<()> {
        // Validate all package names before execution
        for pkg in packages {
            validate_package_name(pkg)?;
        }

        let args: Vec<&str> = packages.iter().map(|s| s.as_str()).collect();
        let args = self.pm.purge_command(&args, self.auto_yes);
        self.execute_command(&args).await
    }

    /// Update package lists
    pub async fn refresh(&self) -> Result<()> {
        let args = self.pm.refresh_command();
        // No loading spinner: the workflow layer shows the section header.
        // Uses streaming execute_command for real-time output.
        self.execute_command(&args).await
    }

    /// Update all packages via the native package manager.
    ///
    /// On pacman:
    /// 1. Sync DBs (`pacman -Sy`)
    /// 2. Precheck pending upgrades (`pacman -Qu`)
    /// 3. If any Arch-family keyring needs upgrade, apply those alone first
    /// 4. Upgrade the rest (`pacman -Su`)
    ///
    /// Otherwise runs the package manager's normal update command.
    pub async fn update(&self) -> Result<()> {
        if matches!(self.pm, PackageManager::Pacman) {
            self.ensure_arch_keyring_if_needed(true).await?;
            // DB already synced in the precheck; upgrade without re-syncing.
            let args = self.pm.upgrade_command(self.auto_yes);
            return self.execute_command(&args).await;
        }

        let args = self.pm.update_command(self.auto_yes);
        self.execute_command(&args).await
    }

    /// Update exactly one native package without widening the operation.
    pub async fn update_package(&self, name: &str) -> Result<()> {
        validate_package_name(name)?;
        let args = self
            .pm
            .update_package_command(name, self.auto_yes)
            .ok_or_else(|| {
                IiError::InvalidOperation(format!(
                    "Targeted native update of '{}' is unsupported by {:?}: partial upgrades are unsupported",
                    name, self.pm
                ))
            })?;
        self.execute_command(&args).await
    }

    /// Report whether this backend can update one package safely.
    pub fn supports_targeted_update(&self) -> bool {
        self.pm.supports_targeted_update()
    }

    pub fn package_manager_name(&self) -> &'static str {
        self.pm.name()
    }

    /// Install an exact repository version when the backend has safe syntax
    /// for requesting a downgrade. Availability is left to the manager.
    pub async fn install_version(
        &self,
        package: &str,
        version: &str,
        downgrade: bool,
    ) -> Result<()> {
        validate_package_name(package)?;
        if version.is_empty()
            || version.starts_with('-')
            || version
                .chars()
                .any(|character| character.is_control() || character.is_whitespace())
        {
            return Err(IiError::InvalidOperation(format!(
                "Refusing invalid package version '{}' for downgrade",
                version
            )));
        }
        let command = self
            .pm
            .install_version_command(package, version, self.auto_yes, downgrade)
            .ok_or_else(|| {
                IiError::UnsupportedOperation(format!(
                    "{} cannot safely downgrade '{}' to {} without a retained package artifact. Obtain that exact version from the package cache or distribution archive, install it with the package manager, then retry only if the installed version matches.",
                    self.pm.name(), package, version
                ))
            })?;
        self.execute_command(&command).await.map_err(|error| {
            IiError::PackageOperationFailed(format!(
                "{} could not install '{}' version {}: {}. Confirm that this exact version is still available in configured repositories or the distribution archive.",
                self.pm.name(), package, version, error
            ))
        })
    }

    /// Discover pending native updates using a read-only package-manager query.
    pub async fn available_updates(&self) -> Result<Vec<String>> {
        let command = self.pm.available_updates_command();
        let args: Vec<&str> = command.iter().map(String::as_str).collect();
        let output = self.executor.execute_capture(args[0], &args[1..]).await?;
        Ok(self.pm.parse_available_update_names(&output))
    }

    /// Precheck pending upgrades and, only if needed, upgrade Arch keyring
    /// packages alone before the user-facing install/update.
    ///
    /// When `sync_first` is true (full system update), syncs databases first so
    /// `pacman -Qu` reflects remote state. Install uses `sync_first = false` to
    /// avoid turning every install into a partial sync.
    async fn ensure_arch_keyring_if_needed(&self, sync_first: bool) -> Result<()> {
        if !matches!(self.pm, PackageManager::Pacman) {
            return Ok(());
        }

        if self.dry_run {
            tracing::info!(
                "[DRY RUN] Would precheck Arch keyring upgrades (sync_first={})",
                sync_first
            );
            return Ok(());
        }

        if sync_first {
            if let Some(sync_cmd) = self.pm.sync_databases_command() {
                tracing::debug!("Syncing pacman databases before keyring precheck");
                self.execute_command(&sync_cmd).await?;
            }
        }

        let pending = self.query_pacman_upgrades().await?;
        let keyrings = PackageManager::filter_keyring_packages(&pending);
        if keyrings.is_empty() {
            tracing::debug!("No pending Arch keyring upgrades");
            return Ok(());
        }

        tracing::info!(
            "Arch keyring package(s) need upgrade; applying first: {}",
            keyrings.join(", ")
        );
        let keyring_refs: Vec<&str> = keyrings.iter().map(String::as_str).collect();
        let cmd = self
            .pm
            .keyring_only_install_command(&keyring_refs, self.auto_yes)
            .expect("pacman keyring command");
        self.execute_command(&cmd).await
    }

    /// Query package names with pending upgrades via `pacman -Qu`.
    ///
    /// Treats query failure / non-zero exit as "no pending upgrades" so a
    /// transient `-Qu` status cannot block the user operation.
    async fn query_pacman_upgrades(&self) -> Result<Vec<String>> {
        let Some(cmd) = self.pm.list_upgrades_command() else {
            return Ok(Vec::new());
        };
        let args_str: Vec<&str> = cmd.iter().map(|s| s.as_str()).collect();
        match self
            .executor
            .execute_capture(args_str[0], &args_str[1..])
            .await
        {
            Ok(output) => Ok(PackageManager::parse_pacman_upgrade_names(&output)),
            Err(e) => {
                // `pacman -Qu` may exit non-zero when nothing is outdated.
                tracing::debug!("pacman -Qu returned error (treating as no upgrades): {}", e);
                Ok(Vec::new())
            }
        }
    }

    /// Upgrade all packages via the native package manager.
    pub async fn upgrade(&self) -> Result<()> {
        let args = self.pm.upgrade_command(self.auto_yes);
        self.execute_command(&args).await
    }

    /// Check if update command already performs upgrade (e.g., pacman -Syu, dnf update)
    pub fn update_includes_upgrade(&self) -> bool {
        self.pm.update_includes_upgrade()
    }

    /// Check if a package is installed
    pub async fn check_installed(&self, package: &str) -> Result<bool> {
        let args = self.pm.check_installed_command(package);

        // Never use sudo for query operations
        let args_str: Vec<&str> = args.iter().map(|s| s.as_str()).collect();

        let output_res = if self.dry_run {
            Ok("DRY RUN".to_string())
        } else {
            self.executor
                .execute_capture(args_str[0], &args_str[1..])
                .await
        };

        match output_res {
            Ok(_) => {
                if self.dry_run {
                    tracing::info!("[DRY RUN] Checked installed: {}", package);
                }
                Ok(true)
            }
            Err(_) => Ok(false), // Assuming error means not found/failed
        }
    }

    /// Search for a package
    pub async fn search(&self, package: &str) -> Result<bool> {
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

        if self.dry_run {
            tracing::info!("[DRY RUN] Search {}", package);
            return Ok(true);
        }

        let args_str: Vec<&str> = search_cmd.iter().map(|s| s.as_str()).collect();
        let output = self
            .executor
            .execute_capture(args_str[0], &args_str[1..])
            .await;

        match output {
            Ok(out) => Ok(!out.is_empty()),
            Err(_) => Ok(false),
        }
    }

    /// Get the currently installed version of a package
    pub async fn get_installed_version(&self, package: &str) -> Result<Option<String>> {
        let args = match self.pm {
            PackageManager::Pacman => {
                vec![
                    "pacman".to_string(),
                    "-Q".to_string(),
                    "--color".to_string(),
                    "never".to_string(),
                    package.to_string(),
                ]
            }
            PackageManager::Apt => {
                vec![
                    "dpkg-query".to_string(),
                    "-W".to_string(),
                    "-f".to_string(),
                    "${Version}".to_string(),
                    package.to_string(),
                ]
            }
            PackageManager::Dnf | PackageManager::Zypper => {
                vec![
                    "rpm".to_string(),
                    "-q".to_string(),
                    "--qf".to_string(),
                    "%{VERSION}-%{RELEASE}".to_string(),
                    package.to_string(),
                ]
            }
            PackageManager::Apk => {
                vec![
                    "apk".to_string(),
                    "info".to_string(),
                    "-vv".to_string(),
                    package.to_string(),
                ]
            }
        };

        let args_str: Vec<&str> = args.iter().map(|s| s.as_str()).collect();

        if self.dry_run {
            tracing::info!("[DRY RUN] Get installed version: {}", package);
            return Ok(Some("dry-run-version".to_string()));
        }

        let output = self
            .executor
            .execute_capture(args_str[0], &args_str[1..])
            .await;

        match output {
            Ok(stdout) => {
                let version = stdout.trim().to_string();
                if version.is_empty() || version.contains("not installed") {
                    Ok(None)
                } else {
                    // For apk, parse the version from multi-line output
                    let version = if self.pm == PackageManager::Apk {
                        version
                            .lines()
                            .find(|l| l.contains(package))
                            .and_then(|l| l.split_whitespace().nth(1))
                            .unwrap_or(&version)
                            .to_string()
                    } else {
                        version
                    };

                    Ok(Some(version))
                }
            }
            Err(_) => Ok(None),
        }
    }

    /// Get the latest available version from repositories
    pub async fn get_available_version(&self, package: &str) -> Result<Option<String>> {
        let args = match self.pm {
            PackageManager::Pacman => {
                vec![
                    "pacman".to_string(),
                    "-Si".to_string(),
                    "--color".to_string(),
                    "never".to_string(),
                    package.to_string(),
                ]
            }
            PackageManager::Apt => {
                vec![
                    "apt-cache".to_string(),
                    "show".to_string(),
                    "--no-all-versions".to_string(),
                    package.to_string(),
                ]
            }
            PackageManager::Dnf => {
                vec![
                    "dnf".to_string(),
                    "info".to_string(),
                    "--available".to_string(),
                    package.to_string(),
                ]
            }
            PackageManager::Zypper => {
                vec![
                    "zypper".to_string(),
                    "info".to_string(),
                    package.to_string(),
                ]
            }
            PackageManager::Apk => {
                vec!["apk".to_string(), "info".to_string(), package.to_string()]
            }
        };

        let args_str: Vec<&str> = args.iter().map(|s| s.as_str()).collect();

        if self.dry_run {
            tracing::info!("[DRY RUN] Get available version: {}", package);
            return Ok(Some("dry-run-latest".to_string()));
        }

        let output = self
            .executor
            .execute_capture(args_str[0], &args_str[1..])
            .await;

        match output {
            Ok(stdout) => {
                let version = self.parse_available_version(&stdout, package);
                Ok(version)
            }
            Err(_) => Ok(None),
        }
    }

    fn parse_available_version(&self, output: &str, package: &str) -> Option<String> {
        match self.pm {
            PackageManager::Pacman => output
                .lines()
                .find(|l| l.starts_with("Version"))
                .and_then(|l| l.split(':').nth(1))
                .map(|v| v.trim().to_string()),
            PackageManager::Apt => output
                .lines()
                .find(|l| l.starts_with("Version:"))
                .and_then(|l| l.split(':').nth(1))
                .map(|v| v.trim().to_string()),
            PackageManager::Dnf | PackageManager::Zypper => output
                .lines()
                .find(|l| l.contains("Version") || l.contains(package))
                .and_then(|l| l.split(':').nth(1).or_else(|| l.split_whitespace().nth(1)))
                .map(|v| v.trim().to_string()),
            PackageManager::Apk => output
                .lines()
                .find(|l| l.contains(package))
                .and_then(|l| l.split_whitespace().nth(1))
                .map(|v| v.trim().to_string()),
        }
    }

    /// Install Flatpak with user/system mode
    pub async fn install_flatpak(&self, package: &str, user_mode: bool) -> Result<()> {
        let mut args = vec!["flatpak".to_string(), "install".to_string()];
        if user_mode {
            args.push("--user".to_string());
        }
        args.push("-y".to_string());
        args.push(strip_flatpak_prefix(package).to_string());

        self.show_loading(&format!("Installing Flatpak package {}...", package), 2);
        self.execute_command(&args).await
    }

    /// Uninstall Flatpak with user/system mode.
    pub async fn uninstall_flatpak(&self, package: &str, user_mode: bool) -> Result<()> {
        let mut args = vec!["flatpak".to_string(), "uninstall".to_string()];
        if user_mode {
            args.push("--user".to_string());
        } else {
            args.push("--system".to_string());
        }
        args.push("-y".to_string());
        args.push(strip_flatpak_prefix(package).to_string());

        self.show_loading(&format!("Uninstalling Flatpak package {}...", package), 2);
        self.execute_command(&args).await
    }

    /// Update Flatpak packages. When `package` is None, all Flatpak packages are updated.
    pub async fn update_flatpak(
        &self,
        package: Option<&str>,
        user_mode: Option<bool>,
    ) -> Result<()> {
        let mut args = vec!["flatpak".to_string(), "update".to_string()];
        match user_mode {
            Some(true) => args.push("--user".to_string()),
            Some(false) => args.push("--system".to_string()),
            None => {}
        }
        args.push("-y".to_string());
        if let Some(package) = package {
            args.push(strip_flatpak_prefix(package).to_string());
        }

        let label = package.unwrap_or("all Flatpak packages");
        self.show_loading(&format!("Updating {}...", label), 2);
        self.execute_command(&args).await
    }

    /// Return the installed commit hash for a Flatpak app, if queryable.
    pub async fn flatpak_show_commit(&self, package: &str) -> Result<Option<String>> {
        let args = [
            "flatpak".to_string(),
            "info".to_string(),
            "--show-commit".to_string(),
            strip_flatpak_prefix(package).to_string(),
        ];

        if self.dry_run {
            return Ok(None);
        }

        let args_str: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let output = self
            .executor
            .execute_capture(args_str[0], &args_str[1..])
            .await;
        match output {
            Ok(stdout) => {
                let commit = stdout.trim().to_string();
                if commit.is_empty() || commit.contains("error") {
                    Ok(None)
                } else {
                    Ok(Some(commit))
                }
            }
            Err(_) => Ok(None),
        }
    }

    /// Pin a Flatpak app to a specific commit.
    pub async fn update_flatpak_commit(&self, package: &str, commit: &str) -> Result<()> {
        let mut args = vec![
            "flatpak".to_string(),
            "update".to_string(),
            "-y".to_string(),
        ];
        args.push(format!("--commit={}", commit));
        args.push(strip_flatpak_prefix(package).to_string());

        self.show_loading(
            &format!(
                "Pinning Flatpak package {} to commit {}...",
                package, commit
            ),
            2,
        );
        self.execute_command(&args).await
    }

    /// Install AppImage to specified path
    pub async fn install_appimage(&self, package: &str, install_path: &str) -> Result<()> {
        let system_mode = install_path.starts_with('/');
        let package_name = crate::app::appimage::infer_package_name(package);
        let handler =
            crate::app::appimage::AppImageHandler::new(&self.config, system_mode, self.dry_run);

        self.show_loading(&format!("Installing AppImage {}...", package_name), 2);

        handler.install(package, &package_name, None).await?;
        Ok(())
    }

    /// Install cross-distro package to specified path
    pub async fn install_cross_distro(&self, package: &str, install_path: &str) -> Result<()> {
        // Validate package name
        validate_package_name(package)?;

        // Expand ~ to home directory
        let expanded_path = expand_tilde(install_path);

        // Create install directory if it doesn't exist
        std::fs::create_dir_all(&expanded_path).map_err(IiError::IoError)?;

        self.show_loading(
            &format!(
                "Installing cross-distro package {} to {}...",
                package, expanded_path
            ),
            2,
        );

        if self.dry_run {
            tracing::info!(
                "[DRY RUN] Would install cross-distro package '{}' to '{}'",
                package,
                expanded_path
            );
            return Ok(());
        }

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
        let config = crate::config::Config::default();
        let executor = PackageManagerExecutor::with_pm(PackageManager::Apt, &config);
        assert_eq!(executor.pm, PackageManager::Apt);
        assert!(!executor.sudo);
    }

    #[test]
    fn test_sudo_flag() {
        let config = crate::config::Config::default();
        let executor = PackageManagerExecutor::with_pm(PackageManager::Pacman, &config).with_sudo();
        assert!(executor.sudo);
    }

    #[test]
    fn test_validate_package_name_delegation() {
        // This confirms the delegation works by checking one invalid case
        // The main validation logic is tested in src/validation.rs
        assert!(validate_package_name("invalid name").is_err());
        assert!(validate_package_name("valid-name").is_ok());
    }

    #[test]
    fn command_failure_message_preserves_backend_diagnostic() {
        let message = command_failure_message(
            "apt",
            "exit status: 100",
            "E: Could not get lock /var/lib/dpkg/lock-frontend. Are you root?",
        );

        assert_eq!(
            message,
            "apt exited with exit status: 100\nE: Could not get lock /var/lib/dpkg/lock-frontend. Are you root?"
        );
    }

    #[tokio::test]
    async fn test_allowed_commands_none_allows_execute_command() {
        let config = crate::config::Config::default();
        let executor = PackageManagerExecutor::with_pm(PackageManager::Apt, &config).with_dry_run();

        let result = executor
            .execute_command(&[
                "apt".to_string(),
                "install".to_string(),
                "test-package".to_string(),
            ])
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_allowed_commands_empty_allows_execute_command() {
        let config = crate::config::Config::default();
        let executor = PackageManagerExecutor::with_pm(PackageManager::Apt, &config)
            .with_allowed_commands(Some(vec![]))
            .with_dry_run();

        let result = executor
            .execute_command(&[
                "apt".to_string(),
                "install".to_string(),
                "test-package".to_string(),
            ])
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_allowed_commands_reject_unlisted_package_manager() {
        let config = crate::config::Config::default();
        let executor = PackageManagerExecutor::with_pm(PackageManager::Dnf, &config)
            .with_allowed_commands(Some(vec!["apt".to_string()]));

        let err = executor
            .execute_command(&[
                "dnf".to_string(),
                "install".to_string(),
                "test-package".to_string(),
            ])
            .await
            .unwrap_err();

        assert!(matches!(err, IiError::CommandNotAllowed(cmd) if cmd == "dnf"));
    }

    #[tokio::test]
    async fn test_check_installed_returns_true_in_dry_run() {
        let config = crate::config::Config::default();
        let executor = PackageManagerExecutor::with_pm(PackageManager::Apt, &config).with_dry_run();

        assert!(executor.check_installed("test-package").await.unwrap());
    }
}

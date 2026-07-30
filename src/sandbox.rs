use std::path::{Path, PathBuf};
use std::process::Command;

/// Abstraction for sandboxed command execution
///
/// # Privilege Dropping
///
/// When `uid`/`gid` are set, the sandbox attempts to drop privileges using:
///
/// 1. **bwrap** (preferred): Uses `--uid`/`--gid` flags natively
/// 2. **setpriv** (fallback for unshare/direct): Uses `--reuid`/`--regid` flags
///
/// If privilege dropping is requested but no tool is available, the sandbox
/// **fails securely** by returning a command that will fail, rather than
/// silently running with elevated privileges.
///
/// # Security Model
///
/// - **bwrap**: Full isolation with namespace support and privilege dropping
/// - **unshare**: Limited isolation (network only), privilege drop via setpriv
/// - **direct**: No isolation, privilege drop via setpriv (fails if unavailable)
#[derive(Debug)]
pub struct Sandbox {
    program: String,
    args: Vec<String>,
    bind_mounts: Vec<(PathBuf, PathBuf, bool)>, // (src, dest, readonly)
    envs: Vec<(String, String)>,
    network: bool,
    cwd: Option<PathBuf>,
    uid: Option<u32>,
    gid: Option<u32>,
}

/// Result of sandbox command construction
enum SandboxCommandResult {
    /// Successfully constructed command
    Ok(Command),
    /// Privilege dropping was requested but no tool is available
    /// The operation must fail securely rather than run as root
    PrivilegeDropFailed(String),
}

impl Sandbox {
    /// Create a new sandboxed command
    pub fn new(program: &str) -> Self {
        Self {
            program: program.to_string(),
            args: Vec::new(),
            bind_mounts: Vec::new(),
            envs: Vec::new(),
            network: true, // Default to allowing network
            cwd: None,
            uid: None,
            gid: None,
        }
    }

    /// Add an argument
    pub fn arg<S: Into<String>>(mut self, arg: S) -> Self {
        self.args.push(arg.into());
        self
    }

    /// Add multiple arguments
    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        for arg in args {
            self.args.push(arg.into());
        }
        self
    }

    /// Bind mount a directory
    pub fn bind<P: AsRef<Path>>(mut self, src: P, dest: P, readonly: bool) -> Self {
        self.bind_mounts.push((
            src.as_ref().to_path_buf(),
            dest.as_ref().to_path_buf(),
            readonly,
        ));
        self
    }

    /// Set environment variable
    pub fn env<K, V>(mut self, key: K, val: V) -> Self
    where
        K: Into<String>,
        V: Into<String>,
    {
        self.envs.push((key.into(), val.into()));
        self
    }

    /// Disable network access
    pub fn without_network(mut self) -> Self {
        self.network = false;
        self
    }

    /// Set working directory
    pub fn current_dir<P: AsRef<Path>>(mut self, dir: P) -> Self {
        self.cwd = Some(dir.as_ref().to_path_buf());
        self
    }

    /// Set user ID to run as (if supported by sandboxer)
    pub fn uid(mut self, uid: u32) -> Self {
        self.uid = Some(uid);
        self
    }

    /// Set group ID to run as (if supported by sandboxer)
    pub fn gid(mut self, gid: u32) -> Self {
        self.gid = Some(gid);
        self
    }

    /// Convert to a std::process::Command
    ///
    /// # Security
    ///
    /// If privilege dropping is requested (uid/gid set) but no sandboxing
    /// tool is available, this returns a command that will fail with a
    /// clear error message. This prevents operations from silently running
    /// with elevated privileges.
    pub fn into_command(self) -> Command {
        match self.try_into_command() {
            SandboxCommandResult::Ok(cmd) => cmd,
            SandboxCommandResult::PrivilegeDropFailed(reason) => {
                tracing::error!(
                    "SECURITY: Privilege dropping requested but failed: {}",
                    reason
                );
                tracing::error!("To fix: install bubblewrap (bwrap) or util-linux (setpriv)");
                tracing::error!(
                    "  apt install bubblewrap util-linux | pacman -S bubblewrap util-linux"
                );

                // Fail securely: return a command that will fail with a clear message
                // Using 'false' which always exits with code 1
                let mut cmd = Command::new("false");
                cmd.env("II_PRIVILEGE_DROP_ERROR", &reason);
                cmd
            }
        }
    }

    /// Internal: try to construct a command, returning error info on failure
    fn try_into_command(self) -> SandboxCommandResult {
        // Detect available sandbox tools
        if let Ok(path) = which::which("bwrap") {
            tracing::debug!("Using bwrap for sandboxing");
            return SandboxCommandResult::Ok(self.build_bwrap(path));
        }

        // Fallback to unshare if available
        if let Ok(path) = which::which("unshare") {
            tracing::warn!("bwrap not available, falling back to unshare (limited isolation)");
            return self.build_unshare_with_privilege_check(path);
        }

        // Fallback to direct execution
        if self.uid.is_some() || self.gid.is_some() {
            // Privilege dropping requested but no sandboxing tools available
            tracing::warn!(
                "No sandboxing tools (bwrap, unshare) found. Running command directly without isolation."
            );
            tracing::warn!(
                "For proper sandboxing, install bubblewrap: apt install bubblewrap | pacman -S bubblewrap"
            );
            return self.build_direct_with_privilege_check();
        }

        // No privilege dropping needed, direct execution is safe
        tracing::warn!(
            "No sandboxing tools (bwrap, unshare) found. Running command directly without isolation."
        );
        tracing::warn!(
            "For proper sandboxing, install bubblewrap: apt install bubblewrap | pacman -S bubblewrap"
        );
        SandboxCommandResult::Ok(self.build_direct_simple())
    }

    fn build_bwrap(self, bwrap_path: PathBuf) -> Command {
        let mut cmd = Command::new(bwrap_path);

        // Core isolation
        cmd.arg("--dev-bind").arg("/").arg("/"); // Start with full access (pragmatic for build tools)
                                                 // Note: Ideally we'd whitelist, but for makepkg we need a lot (gcc, pacman, libs, etc.)
                                                 // We rely on network isolation and user dropping for security primarily here.

        if !self.network {
            cmd.arg("--unshare-net");
        }

        cmd.arg("--die-with-parent");

        // Environment
        for (k, v) in &self.envs {
            cmd.arg("--setenv").arg(k).arg(v);
        }

        // CWD
        if let Some(cwd) = &self.cwd {
            cmd.arg("--chdir").arg(cwd);
        }

        // Bind mounts (overrides)
        for (src, dest, readonly) in &self.bind_mounts {
            if *readonly {
                cmd.arg("--ro-bind").arg(src).arg(dest);
            } else {
                cmd.arg("--bind").arg(src).arg(dest);
            }
        }

        // Privilege drop inside the sandbox.
        //
        // Prefer `setpriv` as the payload wrapper: it works without creating a
        // user namespace, which matters on kernels with
        // `kernel.unprivileged_userns_clone=0` and avoids bwrap's requirement
        // that `--uid`/`--gid` only work with `--unshare-user`/`--userns`.
        //
        // Fall back to bwrap-native mapping when setpriv is unavailable.
        let (program, args) = if let Some(uid) = self.uid {
            if let Ok(setpriv) = which::which("setpriv") {
                let mut drop_args = Vec::new();
                drop_args.push("--reuid".to_string());
                drop_args.push(uid.to_string());
                if let Some(gid) = self.gid {
                    drop_args.push("--regid".to_string());
                    drop_args.push(gid.to_string());
                    drop_args.push("--clear-groups".to_string());
                }
                drop_args.push(self.program.clone());
                drop_args.extend(self.args.clone());
                tracing::debug!(
                    "Using setpriv inside bwrap for privilege drop (uid={}, gid={:?})",
                    uid,
                    self.gid
                );
                (setpriv.to_string_lossy().to_string(), drop_args)
            } else {
                // Modern bubblewrap: "--uid requires --unshare-user or --userns"
                cmd.arg("--unshare-user");
                cmd.arg("--uid").arg(uid.to_string());
                if let Some(gid) = self.gid {
                    cmd.arg("--gid").arg(gid.to_string());
                }
                tracing::debug!(
                    "setpriv unavailable; using bwrap --unshare-user with --uid/--gid"
                );
                (self.program.clone(), self.args.clone())
            }
        } else {
            (self.program.clone(), self.args.clone())
        };

        // Target Command
        cmd.arg("--");
        cmd.arg(program);
        cmd.args(args);

        cmd
    }

    /// Build unshare command with privilege drop check
    fn build_unshare_with_privilege_check(self, unshare_path: PathBuf) -> SandboxCommandResult {
        match self.wrap_in_privilege_dropper() {
            PrivilegeDropResult::Ok { program, args } => {
                let mut cmd = Command::new(unshare_path);

                if !self.network {
                    cmd.arg("--net");
                }

                // Apply envs to the unshare command (which propagates to child)
                for (k, v) in &self.envs {
                    cmd.env(k, v);
                }

                if let Some(cwd) = &self.cwd {
                    cmd.current_dir(cwd);
                }

                cmd.arg(program);
                cmd.args(args);

                SandboxCommandResult::Ok(cmd)
            }
            PrivilegeDropResult::Failed { reason } => {
                SandboxCommandResult::PrivilegeDropFailed(reason)
            }
        }
    }

    /// Build direct command with privilege drop check
    fn build_direct_with_privilege_check(self) -> SandboxCommandResult {
        match self.wrap_in_privilege_dropper() {
            PrivilegeDropResult::Ok { program, args } => {
                let mut cmd = Command::new(program);
                cmd.args(args);

                for (k, v) in &self.envs {
                    cmd.env(k, v);
                }

                if let Some(cwd) = &self.cwd {
                    cmd.current_dir(cwd);
                }

                SandboxCommandResult::Ok(cmd)
            }
            PrivilegeDropResult::Failed { reason } => {
                SandboxCommandResult::PrivilegeDropFailed(reason)
            }
        }
    }

    /// Build direct command without privilege dropping (when uid/gid not set)
    fn build_direct_simple(self) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args);

        for (k, v) in &self.envs {
            cmd.env(k, v);
        }

        if let Some(cwd) = &self.cwd {
            cmd.current_dir(cwd);
        }

        cmd
    }

    /// Helper to wrap the program/args in a privilege-dropping tool
    /// when the sandboxer itself doesn't support it natively (like unshare/direct).
    ///
    /// # Security
    ///
    /// If privilege dropping is requested (uid set) but no tool is available,
    /// this returns `PrivilegeDropResult::Failed` rather than silently
    /// continuing with elevated privileges.
    fn wrap_in_privilege_dropper(&self) -> PrivilegeDropResult {
        if let Some(uid) = self.uid {
            // Use `setpriv` which works with numeric UIDs directly
            if let Ok(setpriv) = which::which("setpriv") {
                let mut args = Vec::new();
                args.push("--reuid".to_string());
                args.push(uid.to_string());
                if let Some(gid) = self.gid {
                    args.push("--regid".to_string());
                    args.push(gid.to_string());
                    args.push("--clear-groups".to_string());
                }

                args.push(self.program.clone());
                args.extend(self.args.clone());

                tracing::debug!(
                    "Using setpriv to drop privileges to uid={}, gid={:?}",
                    uid,
                    self.gid
                );
                return PrivilegeDropResult::Ok {
                    program: setpriv.to_string_lossy().to_string(),
                    args,
                };
            }

            // CRITICAL SECURITY: If we cannot drop privileges, we must fail
            // rather than continue as root. The old behavior of just warning
            // was a security vulnerability.
            let reason = format!(
                "Privilege dropping requested (uid={}) but setpriv not found. \
                 Install util-linux package for setpriv, or use bwrap which supports --uid/--gid natively.",
                uid
            );
            tracing::error!("{}", reason);
            return PrivilegeDropResult::Failed { reason };
        }

        // No privilege dropping needed
        PrivilegeDropResult::Ok {
            program: self.program.clone(),
            args: self.args.clone(),
        }
    }

    /// Legacy method kept for backward compatibility with existing tests.
    /// Use `wrap_in_privilege_dropper` instead for new code.
    #[cfg(test)]
    fn wrap_in_runuser_if_needed(&self) -> (String, Vec<String>) {
        match self.wrap_in_privilege_dropper() {
            PrivilegeDropResult::Ok { program, args } => (program, args),
            PrivilegeDropResult::Failed { reason } => {
                // Return a failing command for backward compatibility
                tracing::error!("{}", reason);
                ("false".to_string(), vec![])
            }
        }
    }
}

/// Result of attempting to wrap a command in a privilege dropper
enum PrivilegeDropResult {
    /// Successfully wrapped command with privilege dropping
    Ok { program: String, args: Vec<String> },
    /// Privilege dropping failed - operation must not proceed
    Failed { reason: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sandbox_builder() {
        let sb = Sandbox::new("echo").arg("hello");
        assert_eq!(sb.program, "echo");
        assert_eq!(sb.args, vec!["hello"]);
    }

    #[test]
    fn test_sandbox_config() {
        let sb = Sandbox::new("test")
            .uid(1000)
            .gid(1001)
            .without_network()
            .env("KEY", "VALUE");

        assert_eq!(sb.uid, Some(1000));
        assert_eq!(sb.gid, Some(1001));
        assert!(!sb.network);
        assert_eq!(sb.envs, vec![("KEY".to_string(), "VALUE".to_string())]);
    }

    #[test]
    fn test_wrap_in_privilege_dropper_no_priv_drop() {
        let sb = Sandbox::new("echo").arg("hello");
        let result = sb.wrap_in_privilege_dropper();

        match result {
            PrivilegeDropResult::Ok { program, args } => {
                assert_eq!(program, "echo");
                assert_eq!(args, vec!["hello"]);
            }
            PrivilegeDropResult::Failed { reason } => {
                panic!(
                    "Should not fail when no privilege dropping needed: {}",
                    reason
                );
            }
        }
    }

    #[test]
    fn test_wrap_in_privilege_dropper_with_setpriv() {
        if which::which("setpriv").is_ok() {
            let sb = Sandbox::new("echo").arg("hello").uid(1000).gid(1001);
            let result = sb.wrap_in_privilege_dropper();

            match result {
                PrivilegeDropResult::Ok { program, args } => {
                    assert!(program.contains("setpriv"));
                    let args_str = args.join(" ");
                    assert!(args_str.contains("--reuid 1000"));
                    assert!(args_str.contains("--regid 1001"));
                    assert!(args_str.contains("echo"));
                    assert!(args_str.contains("hello"));
                }
                PrivilegeDropResult::Failed { reason } => {
                    panic!("setpriv is available but privilege drop failed: {}", reason);
                }
            }
        } else {
            println!("Skipping test: setpriv not available");
        }
    }

    #[test]
    fn test_wrap_in_privilege_dropper_fails_without_setpriv() {
        // This test verifies that when setpriv is not available and
        // privilege dropping is requested, the operation fails securely
        // rather than silently continuing with elevated privileges.
        //
        // We can't easily mock which::which, so we test the behavior
        // indirectly by checking the result type.
        let sb = Sandbox::new("echo").arg("hello").uid(1000).gid(1001);
        let result = sb.wrap_in_privilege_dropper();

        // Either setpriv is available (Ok) or it's not (Failed)
        // Both are valid outcomes depending on the system
        match result {
            PrivilegeDropResult::Ok { program, args } => {
                // setpriv was available
                assert!(program.contains("setpriv"));
                assert!(!args.is_empty());
            }
            PrivilegeDropResult::Failed { reason } => {
                // setpriv not available - this is the secure failure
                assert!(reason.contains("setpriv not found"));
                assert!(reason.contains("uid=1000"));
            }
        }
    }

    // Legacy test kept for backward compatibility
    #[test]
    fn test_wrap_in_runuser_if_needed_no_priv_drop() {
        let sb = Sandbox::new("echo").arg("hello");
        let (prog, args) = sb.wrap_in_runuser_if_needed();

        assert_eq!(prog, "echo");
        assert_eq!(args, vec!["hello"]);
    }

    // Legacy test kept for backward compatibility
    #[test]
    fn test_wrap_in_runuser_if_needed_with_priv_drop() {
        if which::which("setpriv").is_ok() {
            let sb = Sandbox::new("echo").arg("hello").uid(1000).gid(1001);

            let (prog, args) = sb.wrap_in_runuser_if_needed();

            // Should verify it returns setpriv path and args
            assert!(prog.contains("setpriv"));

            // Args should contain --reuid 1000, --regid 1001, echo, hello
            let args_str = args.join(" ");
            assert!(args_str.contains("--reuid 1000"));
            assert!(args_str.contains("--regid 1001"));
            assert!(args_str.contains("echo"));
            assert!(args_str.contains("hello"));
        }
    }

    #[test]
    fn test_bwrap_priv_drop_uses_setpriv_or_unshare_user() {
        let Ok(bwrap_path) = which::which("bwrap") else {
            return;
        };

        let cmd = Sandbox::new("echo")
            .arg("hello")
            .uid(1000)
            .gid(1001)
            .build_bwrap(bwrap_path);
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let joined = args.join(" ");

        if which::which("setpriv").is_ok() {
            // Preferred path: setpriv inside bwrap, no bwrap --uid required
            assert!(
                joined.contains("setpriv") || args.iter().any(|a| a.contains("setpriv")),
                "expected setpriv in bwrap payload, got: {joined}"
            );
            assert!(
                joined.contains("--reuid"),
                "expected setpriv --reuid, got: {joined}"
            );
            assert!(
                !args.iter().any(|a| a == "--uid"),
                "setpriv path should not also pass bwrap --uid: {joined}"
            );
        } else {
            // Fallback: bwrap-native mapping needs a user namespace
            assert!(
                args.iter().any(|a| a == "--unshare-user"),
                "expected --unshare-user with --uid fallback, got: {joined}"
            );
            assert!(
                args.windows(2).any(|w| w[0] == "--uid" && w[1] == "1000"),
                "expected --uid 1000, got: {joined}"
            );
        }

        assert!(joined.contains("echo"));
        assert!(joined.contains("hello"));
    }

    #[test]
    fn test_bwrap_without_uid_does_not_force_user_ns() {
        let Ok(bwrap_path) = which::which("bwrap") else {
            return;
        };

        let cmd = Sandbox::new("true").build_bwrap(bwrap_path);
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(
            !args.iter().any(|a| a == "--unshare-user"),
            "should not unshare user when no privilege drop: {:?}",
            args
        );
        assert!(!args.iter().any(|a| a == "--uid"));
    }
}

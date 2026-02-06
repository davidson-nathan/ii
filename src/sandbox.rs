use std::path::{Path, PathBuf};
use std::process::Command;
// use crate::core::errors::{IiError, Result};

/// Abstraction for sandboxed command execution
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
        self.bind_mounts.push((src.as_ref().to_path_buf(), dest.as_ref().to_path_buf(), readonly));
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
    pub fn into_command(self) -> Command {
        // Detect available sandbox tools
        if let Some(path) = which::which("bwrap").ok() {
            return self.build_bwrap(path);
        }
        
        // Fallback to unshare if available
        if let Some(path) = which::which("unshare").ok() {
            return self.build_unshare(path);
        }

        // Fallback to direct execution
        tracing::warn!("No sandboxing tools (bwrap, unshare) found. Running command directly.");
        self.build_direct()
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

        // User Drop (bwrap doesn't strictly drop privs like runuser unless we use user namespaces mapping)
        // If we are root, bwrap stays root inside standardly unless we map.
        // But makepkg refuses to run as root.
        // If we need to drop privs, bwrap --uid <uid> --gid <gid> works.
        if let Some(uid) = self.uid {
            cmd.arg("--uid").arg(uid.to_string());
        }
        if let Some(gid) = self.gid {
            cmd.arg("--gid").arg(gid.to_string());
        }

        // Target Command
        cmd.arg("--");
        cmd.arg(&self.program);
        cmd.args(&self.args);

        cmd
    }

    fn build_unshare(self, unshare_path: PathBuf) -> Command {
        // Construct the inner command (possibly wrapped in runuser if env requires it)
        let (prog, args) = self.wrap_in_runuser_if_needed();
        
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
        
        cmd.arg(prog);
        cmd.args(args);

        cmd
    }

    fn build_direct(self) -> Command {
        let (prog, args) = self.wrap_in_runuser_if_needed();
        
        let mut cmd = Command::new(prog);
        cmd.args(args);
        
        for (k, v) in &self.envs {
            cmd.env(k, v);
        }
        
        if let Some(cwd) = &self.cwd {
            cmd.current_dir(cwd);
        }

        cmd
    }

    /// Helper to wrap the program/args in `runuser` if we need to drop privileges
    /// and the sandboxer itself doesn't support it native (like unshare/direct).
    fn wrap_in_runuser_if_needed(&self) -> (String, Vec<String>) {
        if let Some(uid) = self.uid {
            // We need to resolve UID to username because `runuser` usually takes username.
            // Or we can use `setpriv`. `runuser` is common.
            // Getting username from UID in Rust requires generic mapping.
            // For simplicity, let's assume if we are calling this, we might have the username available 
            // or we use `setpriv --reuid=UID --regid=GID` which works with numeric IDs.
            
            // NOTE: The current Sandbox struct stores uid as u32. 
            // Using `setpriv` is robust for numeric IDs.
            if let Ok(setpriv) = which::which("setpriv") {
                let mut args = Vec::new();
                args.push("--reuid".to_string());
                args.push(uid.to_string());
                if let Some(gid) = self.gid {
                    args.push("--regid".to_string());
                    args.push(gid.to_string());
                    args.push("--clear-groups".to_string());
                }
                
                // Inherit envs? setpriv doesn't clear envs by default unless --reset-env
                
                args.push(self.program.clone());
                args.extend(self.args.clone());
                
                return (setpriv.to_string_lossy().to_string(), args);
            }
            
            // Fallback: This is risky as we can't easily map UID->Name here without extra deps/libc.
            // But MakepkgBuilder KNOWS the username.
            // Maybe we should allow passing username to Sandbox?
            
            // Improvised fallback: skip priv drop if setpriv missing? 
            // Or panic? Secure by default -> Panic or Warn.
            tracing::warn!("Cannot drop privileges (setpriv not found) for DIRECT/UNSHARE execution. Process will run as invoker!");
        }
        
        (self.program.clone(), self.args.clone())
    }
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
        assert_eq!(sb.network, false);
        assert_eq!(sb.envs, vec![("KEY".to_string(), "VALUE".to_string())]);
    }

    #[test]
    fn test_wrap_in_runuser_if_needed_no_priv_drop() {
        let sb = Sandbox::new("echo").arg("hello");
        let (prog, args) = sb.wrap_in_runuser_if_needed();
        
        assert_eq!(prog, "echo");
        assert_eq!(args, vec!["hello"]);
    }

    // Checking if setpriv logic works (requires setpriv being in path for the check to pass branch)
    #[test]
    fn test_wrap_in_runuser_if_needed_with_priv_drop() {
        if which::which("setpriv").is_ok() {
            let sb = Sandbox::new("echo")
                .arg("hello")
                .uid(1000)
                .gid(1001);
            
            let (prog, args) = sb.wrap_in_runuser_if_needed();
            
            // Should verify it returns setpriv path and args
            assert!(prog.contains("setpriv"));
            
            // Args should contain --reuid 1000, --regid 1001, echo, hello
            // Note: args is Vec<String>
            let args_str = args.join(" ");
            assert!(args_str.contains("--reuid 1000"));
            assert!(args_str.contains("--regid 1001"));
            assert!(args_str.contains("echo"));
            assert!(args_str.contains("hello"));
        }
    }
}

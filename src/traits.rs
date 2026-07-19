use crate::core::errors::Result;

const MAX_CAPTURED_STDERR_BYTES: usize = 16 * 1024;

async fn forward_and_capture_stderr(
    mut stderr: tokio::process::ChildStderr,
) -> std::io::Result<String> {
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

/// Trait for executing system commands
/// Allows mocking of shell commands in tests
pub trait CommandExecutor: Send + Sync {
    /// Execute a command and check for success
    fn execute(
        &self,
        command: &str,
        args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>>;

    /// Execute a command and return stdout
    fn execute_capture(
        &self,
        command: &str,
        args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String>> + Send + '_>>;

    /// Execute a command silently (suppress stdout/stderr) and check for success
    fn execute_silent(
        &self,
        command: &str,
        args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>>;
}

// --- Default Implementations ---

pub struct RealCommandExecutor;

impl CommandExecutor for RealCommandExecutor {
    fn execute(
        &self,
        command: &str,
        args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>> {
        let command = command.to_string();
        let args = args.iter().map(|s| s.to_string()).collect::<Vec<_>>();

        Box::pin(async move {
            use std::process::Stdio;
            use tokio::process::Command;

            let mut child = Command::new(&command)
                .args(&args)
                .stdout(Stdio::inherit())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(crate::core::errors::IiError::IoError)?;
            let child_stderr = child.stderr.take().ok_or_else(|| {
                crate::core::errors::IiError::Unknown(
                    "command stderr capture was unavailable".to_string(),
                )
            })?;
            let stderr_task = tokio::spawn(forward_and_capture_stderr(child_stderr));
            let status_result = child.wait().await;
            let stderr = stderr_task
                .await
                .map_err(|error| {
                    crate::core::errors::IiError::Unknown(format!(
                        "failed to collect command error output: {error}"
                    ))
                })?
                .map_err(crate::core::errors::IiError::IoError)?;
            let status = status_result.map_err(crate::core::errors::IiError::IoError)?;

            if !status.success() {
                // Exit code 130 = SIGINT (Ctrl+C), treat as user abort not an error
                if status.code() == Some(130) {
                    return Err(crate::core::errors::IiError::AbortedByUser);
                }
                return Err(crate::core::errors::IiError::CommandFailed(
                    command_failure_message(&command, status, &stderr),
                ));
            }
            Ok(())
        })
    }

    fn execute_capture(
        &self,
        command: &str,
        args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String>> + Send + '_>> {
        let command = command.to_string();
        let args = args.iter().map(|s| s.to_string()).collect::<Vec<_>>();

        Box::pin(async move {
            use tokio::process::Command;

            let output = Command::new(&command)
                .args(&args)
                .output()
                .await
                .map_err(crate::core::errors::IiError::IoError)?;

            if !output.status.success() {
                // Exit code 130 = SIGINT (Ctrl+C), treat as user abort not an error
                if output.status.code() == Some(130) {
                    return Err(crate::core::errors::IiError::AbortedByUser);
                }
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(crate::core::errors::IiError::CommandFailed(format!(
                    "{} failed: {}",
                    command, stderr
                )));
            }

            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        })
    }

    fn execute_silent(
        &self,
        command: &str,
        args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>> {
        let command = command.to_string();
        let args = args.iter().map(|s| s.to_string()).collect::<Vec<_>>();

        Box::pin(async move {
            use std::process::Stdio;
            use tokio::process::Command;

            let output = Command::new(&command)
                .args(&args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .await
                .map_err(crate::core::errors::IiError::IoError)?;

            if !output.status.success() {
                // Exit code 130 = SIGINT (Ctrl+C), treat as user abort not an error
                if output.status.code() == Some(130) {
                    return Err(crate::core::errors::IiError::AbortedByUser);
                }
                // On error, show the stderr for debugging
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(crate::core::errors::IiError::CommandFailed(format!(
                    "{} failed: {}",
                    command, stderr
                )));
            }
            Ok(())
        })
    }
}

/// Mock CommandExecutor for testing
/// Always returns success without executing any command
pub struct MockCommandExecutor;

impl CommandExecutor for MockCommandExecutor {
    fn execute(
        &self,
        _command: &str,
        _args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>> {
        Box::pin(async { Ok(()) })
    }

    fn execute_capture(
        &self,
        _command: &str,
        _args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String>> + Send + '_>> {
        Box::pin(async { Ok(String::new()) })
    }

    fn execute_silent(
        &self,
        _command: &str,
        _args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>> {
        Box::pin(async { Ok(()) })
    }
}

/// Mock CommandExecutor that returns error for testing error handling
pub struct MockFailingCommandExecutor;

impl CommandExecutor for MockFailingCommandExecutor {
    fn execute(
        &self,
        command: &str,
        _args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>> {
        let command = command.to_string();
        Box::pin(async move {
            Err(crate::core::errors::IiError::CommandFailed(format!(
                "Mock failure for command: {}",
                command
            )))
        })
    }

    fn execute_capture(
        &self,
        command: &str,
        _args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String>> + Send + '_>> {
        let command = command.to_string();
        Box::pin(async move {
            Err(crate::core::errors::IiError::CommandFailed(format!(
                "Mock failure for command: {}",
                command
            )))
        })
    }

    fn execute_silent(
        &self,
        command: &str,
        _args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>> {
        let command = command.to_string();
        Box::pin(async move {
            Err(crate::core::errors::IiError::CommandFailed(format!(
                "Mock failure for command: {}",
                command
            )))
        })
    }
}

/// Command executor that records invocations for contract tests.
///
/// Returns success and empty stdout by default. Does not run host commands.
/// Use [`RecordingCommandExecutor::push_capture`] / [`with_captures`] to
/// script `execute_capture` responses (FIFO).
#[derive(Default)]
pub struct RecordingCommandExecutor {
    pub calls: std::sync::Mutex<Vec<(String, Vec<String>)>>,
    capture_queue: std::sync::Mutex<std::collections::VecDeque<String>>,
}

impl RecordingCommandExecutor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a recorder with pre-queued capture stdout responses (FIFO).
    pub fn with_captures(outputs: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let queue = outputs.into_iter().map(Into::into).collect();
        Self {
            calls: std::sync::Mutex::new(Vec::new()),
            capture_queue: std::sync::Mutex::new(queue),
        }
    }

    /// Push a capture response for the next `execute_capture` call.
    pub fn push_capture(&self, output: impl Into<String>) {
        self.capture_queue
            .lock()
            .expect("lock capture queue")
            .push_back(output.into());
    }

    pub fn calls(&self) -> Vec<(String, Vec<String>)> {
        self.calls.lock().expect("lock recording executor").clone()
    }

    pub fn assert_received(&self, command: &str, args: &[&str]) {
        let expected_args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let calls = self.calls();
        assert!(
            calls
                .iter()
                .any(|(c, a)| c == command && a == &expected_args),
            "expected call {} {:?}, got {:?}",
            command,
            args,
            calls
        );
    }
}

impl CommandExecutor for RecordingCommandExecutor {
    fn execute(
        &self,
        command: &str,
        args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>> {
        let command = command.to_string();
        let args = args.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Box::pin(async move {
            self.calls
                .lock()
                .expect("lock recording executor")
                .push((command, args));
            Ok(())
        })
    }

    fn execute_capture(
        &self,
        command: &str,
        args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String>> + Send + '_>> {
        let command = command.to_string();
        let args = args.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Box::pin(async move {
            self.calls
                .lock()
                .expect("lock recording executor")
                .push((command, args));
            let output = self
                .capture_queue
                .lock()
                .expect("lock capture queue")
                .pop_front()
                .unwrap_or_default();
            Ok(output)
        })
    }

    fn execute_silent(
        &self,
        command: &str,
        args: &[&str],
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + '_>> {
        self.execute(command, args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_executor_execute() {
        let executor = MockCommandExecutor;
        let result = executor.execute("echo", &["hello"]).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_mock_executor_execute_capture() {
        let executor = MockCommandExecutor;
        let result = executor.execute_capture("echo", &["hello"]).await;
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "");
    }

    #[tokio::test]
    async fn test_mock_executor_execute_silent() {
        let executor = MockCommandExecutor;
        let result = executor.execute_silent("echo", &["hello"]).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_mock_failing_executor_execute() {
        let executor = MockFailingCommandExecutor;
        let result = executor.execute("failing_command", &[]).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_mock_failing_executor_execute_capture() {
        let executor = MockFailingCommandExecutor;
        let result = executor.execute_capture("failing_command", &[]).await;
        assert!(result.is_err());
    }

    #[test]
    fn command_failure_message_keeps_diagnostic() {
        let message = command_failure_message("apt", "exit status: 100", "E: permission denied");

        assert_eq!(
            message,
            "apt exited with exit status: 100\nE: permission denied"
        );
    }
}

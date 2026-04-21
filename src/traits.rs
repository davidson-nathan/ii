use crate::core::errors::Result;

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
            use tokio::process::Command;

            let status = Command::new(&command)
                .args(&args)
                .status()
                .await
                .map_err(crate::core::errors::IiError::IoError)?;

            if !status.success() {
                // Exit code 130 = SIGINT (Ctrl+C), treat as user abort not an error
                if status.code() == Some(130) {
                    return Err(crate::core::errors::IiError::AbortedByUser);
                }
                return Err(crate::core::errors::IiError::CommandFailed(format!(
                    "{} exited with {}",
                    command, status
                )));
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
    fn test_mock_executor_is_send_sync() {
        // Verify MockCommandExecutor is Send + Sync (required by trait)
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<MockCommandExecutor>();
        assert_send_sync::<MockFailingCommandExecutor>();
    }
}

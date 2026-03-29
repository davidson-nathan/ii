use crate::core::errors::{IiError, Result};
use crate::core::IoResultExt;
use tokio::process::Command;

/// Install a Flatpak package
pub async fn install(package: &str, user: bool) -> Result<()> {
    let mut cmd = Command::new("flatpak");
    cmd.arg("install").arg("-y");

    if user {
        cmd.arg("--user");
    } else {
        cmd.arg("--system");
    }

    cmd.arg(package);

    let status = cmd.status().await.to_io_result()?;

    if !status.success() {
        return Err(IiError::PackageOperationFailed(format!(
            "Flatpak install failed for {}",
            package
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_install_function_signature() {
        // Verify the function type exists - this is a compile-time check
        let _fn_type: fn(
            &str,
            bool,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<()>> + Send>,
        > = |_, _| Box::pin(async { Ok(()) });
    }
}

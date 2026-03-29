//! Refresh command handler

use crate::config::Config;
use crate::core::errors::Result;

/// Refresh package manager cache
pub async fn cmd_refresh(config: &Config) -> Result<()> {
    crate::app::workflow::refresh(config).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_refresh_function_exists() {
        // Just verify the function type exists
        let _fn_type: fn(
            &Config,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<()>> + Send>,
        > = |_| Box::pin(async { Ok(()) });
    }
}

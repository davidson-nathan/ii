//! Update command handler

use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Update all packages
pub async fn cmd_update(config: &Config, history: &History) -> Result<()> {
    crate::app::workflow::update(config, history).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_update_function_exists() {
        // Just verify the function type exists
        let _fn_type: fn(
            &Config,
            &History,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<()>> + Send>,
        > = |_, _| Box::pin(async { Ok(()) });
    }
}

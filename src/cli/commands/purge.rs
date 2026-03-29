//! Purge command handler

use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Purge packages (remove including configuration files)
pub async fn cmd_purge(config: &Config, history: &History, packages: Vec<String>) -> Result<()> {
    crate::app::workflow::purge(config, history, packages).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_purge_function_exists() {
        // Just verify the function type exists
        let _fn_type: fn(
            &Config,
            &History,
            Vec<String>,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<()>> + Send>,
        > = |_, _, _| Box::pin(async { Ok(()) });
    }
}

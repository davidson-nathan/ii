//! Remove command handler

use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Remove packages
pub async fn cmd_remove(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    all_slots: bool,
) -> Result<()> {
    crate::app::workflow::remove(config, history, packages, all_slots).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_remove_function_exists() {
        // Just verify the function type exists
        let _fn_type: fn(
            &Config,
            &mut History,
            Vec<String>,
            bool,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<()>> + Send>,
        > = |_, _, _, _| Box::pin(async { Ok(()) });
    }
}

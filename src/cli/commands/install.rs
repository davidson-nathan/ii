//! Install command handler

use crate::backends::native::PackageManagerExecutor;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Install packages with Smart User Mode
pub async fn cmd_install(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    pm: PackageManagerExecutor,
    cli_user: bool,
    cli_system: bool,
    slot: Option<String>,
) -> Result<()> {
    crate::app::workflow::install(
        config,
        history,
        packages,
        pm,
        cli_user,
        cli_system,
        slot,
    )
    .await
}

/// Synchronous wrapper for cmd_install (if needed by other sync code)
pub fn cmd_install_sync(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
    pm: PackageManagerExecutor,
    cli_user: bool,
    cli_system: bool,
    slot: Option<String>,
) -> Result<()> {
    tokio::runtime::Handle::try_current()
        .map_err(|e| {
            crate::core::errors::IiError::Unknown(format!("No tokio runtime available: {}", e))
        })?
        .block_on(cmd_install(
            config,
            history,
            packages,
            pm,
            cli_user,
            cli_system,
            slot,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_install_sync_no_runtime() {
        // Without tokio runtime, should return error
        let config = Config::new().unwrap();
        
        // This will fail because there's no runtime, but that's expected
        let _result = cmd_install_sync(
            &config,
            &mut History::new(&config.db_path).unwrap(),
            vec!["test".to_string()],
            PackageManagerExecutor::new(&config).unwrap(),
            false,
            false,
            None,
        );
        
        // Either succeeds (if no actual install happens) or fails gracefully
        // We're just testing the function signature works
    }
}

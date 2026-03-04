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

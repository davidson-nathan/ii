//! Refresh command handler

use crate::config::Config;
use crate::error::Result;
use crate::package_manager::PackageManagerExecutor;

/// Refresh package manager cache
pub fn cmd_refresh(config: &Config) -> Result<()> {
    let mut pm = PackageManagerExecutor::new()?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Refreshing package cache");

    match pm.refresh() {
        Ok(_) => {
            tracing::info!("Successfully refreshed package cache");
        }
        Err(e) => {
            tracing::error!("Failed to refresh: {}", e);
            return Err(e);
        }
    }

    Ok(())
}

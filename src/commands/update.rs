//! Update command handler

use crate::config::Config;
use crate::error::Result;
use crate::history::{Action, History};
use crate::package_manager::PackageManagerExecutor;

/// Update all packages
pub async fn cmd_update(config: &Config, history: &History) -> Result<()> {
    let mut pm = PackageManagerExecutor::new(config)?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Updating all packages");

    match pm.update().await {
        Ok(_) => {
            tracing::info!("Successfully updated package lists");
        }
        Err(e) => {
            tracing::error!("Failed to update: {}", e);
            return Err(e);
        }
    }

    match pm.upgrade().await {
        Ok(_) => {
            history.record(Action::Install, "system-upgrade", true, None)?;
            tracing::info!("Successfully upgraded all packages");
        }
        Err(e) => {
            tracing::error!("Failed to upgrade: {}", e);
            return Err(e);
        }
    }

    Ok(())
}

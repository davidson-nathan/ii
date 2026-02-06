//! Purge command handler

use crate::config::Config;
use crate::error::Result;
use crate::history::History;
use crate::package_manager::PackageManagerExecutor;

/// Purge packages (remove including configuration files)
pub async fn cmd_purge(config: &Config, history: &History, packages: Vec<String>) -> Result<()> {
    let mut pm = PackageManagerExecutor::new(config)?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Purging packages: {:?}", packages);

    for package in &packages {
        match pm.purge(&[package.clone()]).await {
            Ok(_) => {
                history.record_purge(package)?;
                tracing::info!("Successfully purged {}", package);
            }
            Err(e) => {
                tracing::error!("Failed to purge {}: {}", package, e);
                return Err(e);
            }
        }
    }

    Ok(())
}

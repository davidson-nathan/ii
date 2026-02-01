//! Remove command handler

use crate::config::Config;
use crate::error::Result;
use crate::history::History;
use crate::package_manager::PackageManagerExecutor;

/// Remove packages
pub fn cmd_remove(config: &Config, history: &History, packages: Vec<String>) -> Result<()> {
    let mut pm = PackageManagerExecutor::new()?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    tracing::info!("Removing packages: {:?}", packages);

    for package in &packages {
        match pm.remove(&[package.clone()]) {
            Ok(_) => {
                history.record_remove(package)?;
                tracing::info!("Successfully removed {}", package);
            }
            Err(e) => {
                tracing::error!("Failed to remove {}: {}", package, e);
                return Err(e);
            }
        }
    }

    Ok(())
}

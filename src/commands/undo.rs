//! Undo command handler

use crate::config::Config;
use crate::error::Result;
use crate::history::{Action, History};
use crate::package_manager::PackageManagerExecutor;

/// Undo an operation
pub fn cmd_undo(config: &Config, history: &mut History, id: i64) -> Result<()> {
    tracing::info!("Undoing operation {}", id);

    let op = history.undo(id)?;

    let mut pm = PackageManagerExecutor::new()?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    match op.action {
        Action::Install => {
            // Undo install = remove
            pm.remove(&[op.package])?;
        }
        Action::Remove => {
            // Undo remove = install
            pm.install(&[op.package])?;
        }
        Action::InstallSys => {
            // Undo install-sys = remove
            pm.remove(&[op.package])?;
        }
        Action::Purge => {
            // Undo purge = install
            pm.install(&[op.package])?;
        }
    }

    tracing::info!("Successfully undid operation {}", id);

    Ok(())
}

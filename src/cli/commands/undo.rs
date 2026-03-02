//! Undo command handler

use crate::backends::native::PackageManagerExecutor;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::{Action, History};

/// Undo an operation
pub async fn cmd_undo(config: &Config, history: &mut History, id: i64) -> Result<()> {
    tracing::info!("Undoing operation {}", id);

    let op = history.undo(id)?;

    let mut pm = PackageManagerExecutor::new(config)?
        .with_sudo()
        .with_animation(config.loading_animation());
    if config.dry_run() {
        pm = pm.with_dry_run();
    }

    match op.action {
        Action::Install => {
            // Undo install = remove
            pm.remove(&[op.package]).await?;
        }
        Action::Remove => {
            // Undo remove = install
            pm.install(&[op.package]).await?;
        }
        Action::InstallSys => {
            // Undo install-sys = remove
            pm.remove(&[op.package]).await?;
        }
        Action::Purge => {
            // Undo purge = install
            pm.install(&[op.package]).await?;
        }
    }

    tracing::info!("Successfully undid operation {}", id);

    Ok(())
}

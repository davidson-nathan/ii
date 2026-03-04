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

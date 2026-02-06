//! Purge command handler

use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Purge packages (remove including configuration files)
pub async fn cmd_purge(config: &Config, history: &History, packages: Vec<String>) -> Result<()> {
    crate::app::workflow::purge(config, history, packages).await
}

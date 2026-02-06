//! Remove command handler

use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Remove packages
pub async fn cmd_remove(config: &Config, history: &History, packages: Vec<String>) -> Result<()> {
    crate::app::workflow::remove(config, history, packages).await
}

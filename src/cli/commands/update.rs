//! Update command handler

use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Update all packages
pub async fn cmd_update(config: &Config, history: &History) -> Result<()> {
    crate::app::workflow::update(config, history).await
}

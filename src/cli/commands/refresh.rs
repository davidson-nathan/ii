//! Refresh command handler

use crate::config::Config;
use crate::core::errors::Result;

/// Refresh package manager cache
pub async fn cmd_refresh(config: &Config) -> Result<()> {
    crate::app::workflow::refresh(config).await
}

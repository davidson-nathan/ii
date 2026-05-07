//! Purge command handler

use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::History;

/// Purge packages (remove including configuration files)
pub async fn cmd_purge(
    config: &Config,
    history: &mut History,
    packages: Vec<String>,
) -> Result<()> {
    crate::app::workflow::purge(config, history, packages).await
}

#[cfg(test)]
mod tests {
    use super::*;

    type PurgeFuture = std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send>>;
}

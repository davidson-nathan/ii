//! Source-aware undo/redo execution handlers.

pub mod appimage;
pub mod cross;
pub mod flatpak;
pub mod git;
pub mod native;

use std::future::Future;
use std::pin::Pin;

use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::{Action, History, Operation};
use crate::core::source::PackageSource;

use appimage::AppImageUndoHandler;
use cross::CrossUndoHandler;
use flatpak::FlatpakUndoHandler;
use git::GitUndoHandler;
use native::NativeUndoHandler;

pub trait UndoHandler {
    fn apply<'a>(
        &'a self,
        history: &'a mut History,
        operation: &'a Operation,
        action: Action,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + 'a>>;
}

pub fn get_handler<'a>(source: &PackageSource, config: &'a Config) -> Box<dyn UndoHandler + 'a> {
    match source {
        PackageSource::Native => Box::new(NativeUndoHandler::new(config)),
        PackageSource::CrossDeb | PackageSource::CrossRpm | PackageSource::CrossTar => {
            Box::new(CrossUndoHandler::new(config))
        }
        PackageSource::GitHub | PackageSource::GitLab => Box::new(GitUndoHandler::new(config)),
        PackageSource::AppImage => Box::new(AppImageUndoHandler::new(config)),
        PackageSource::Flatpak => Box::new(FlatpakUndoHandler::new(config)),
    }
}

pub async fn execute_action(
    config: &Config,
    history: &mut History,
    operation: &Operation,
    action: Action,
) -> Result<()> {
    let handler = get_handler(&operation.source, config);
    handler.apply(history, operation, action).await
}

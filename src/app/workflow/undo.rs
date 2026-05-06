//! Undo workflow orchestration.

use crate::app::appimage::AppImageUndoHandler;
use crate::app::common::undo_handler::UndoHandler;
use crate::app::cross::CrossUndoHandler;
use crate::app::flatpak::FlatpakUndoHandler;
use crate::app::git::GitUndoHandler;
use crate::app::native::NativeUndoHandler;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::{History, Operation};
use crate::core::source::PackageSource;

fn get_handler<'a>(source: &PackageSource, config: &'a Config) -> Box<dyn UndoHandler + 'a> {
    match source {
        PackageSource::Native => Box::new(NativeUndoHandler::new(config)),
        PackageSource::CrossDeb | PackageSource::CrossRpm | PackageSource::CrossZst => {
            Box::new(CrossUndoHandler::new(config))
        }
        PackageSource::Tar => Box::new(crate::app::tar::TarUndoHandler::new(config)),
        PackageSource::GitHub | PackageSource::GitLab => Box::new(GitUndoHandler::new(config)),
        PackageSource::AppImage => Box::new(AppImageUndoHandler::new(config)),
        PackageSource::Flatpak => Box::new(FlatpakUndoHandler::new(config)),
        PackageSource::Url => Box::new(CrossUndoHandler::new(config)),
    }
}

/// Undo an operation by dispatching to the appropriate package handler.
pub async fn undo(config: &Config, history: &mut History, operation: &Operation) -> Result<()> {
    let reverse_action = operation.action.reverse()?;
    let handler = get_handler(&operation.source, config);
    handler.apply(history, operation, reverse_action).await
}

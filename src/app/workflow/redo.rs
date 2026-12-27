//! Redo workflow orchestration.

use crate::app::appimage::AppImageUndoHandler;
use crate::app::common::undo_handler::UndoHandler;
use crate::app::cross::CrossUndoHandler;
use crate::app::flatpak::FlatpakUndoHandler;
use crate::app::git::GitUndoHandler;
use crate::app::native::NativeUndoHandler;
use crate::cli::prompts::PromptBehavior;
use crate::config::Config;
use crate::core::errors::Result;
use crate::core::history::{Action, History, Operation};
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
        PackageSource::Url | PackageSource::Language => Box::new(CrossUndoHandler::new(config)),
    }
}

/// Redo an undone operation by dispatching to the appropriate package handler.
pub async fn redo(
    config: &Config,
    history: &mut History,
    operation: &Operation,
    prompt_behavior: PromptBehavior,
) -> Result<()> {
    if operation.source == PackageSource::Language {
        return crate::app::language::workflow::replay(config, history, operation, true).await;
    }
    if operation.action == Action::Update {
        return super::undo::apply_update(config, history, operation, true, prompt_behavior).await;
    }
    let handler = get_handler(&operation.source, config);
    handler
        .apply(history, operation, operation.action.clone())
        .await
}

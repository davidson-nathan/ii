//! Shared undo handler trait definition.
//!
//! Each package module implements this trait in its own `undo.rs`.
//! The workflow layer dispatches to the appropriate handler.

use std::future::Future;
use std::pin::Pin;

use crate::core::errors::Result;
use crate::core::history::{Action, History, Operation};

/// Trait for package-type-specific undo/redo handlers.
///
/// Each package module (native, cross, flatpak, git, appimage, tar)
/// implements this trait in its own `undo.rs` file.
pub trait UndoHandler {
    fn apply<'a>(
        &'a self,
        history: &'a mut History,
        operation: &'a Operation,
        action: Action,
    ) -> Pin<Box<dyn Future<Output = Result<()>> + 'a>>;
}

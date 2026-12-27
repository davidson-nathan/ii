//! Command handlers for the ii package manager
//!
//! This module contains all command handlers for the CLI, organized by functionality.

pub mod build;
pub mod cleanup;
pub mod config;
pub mod customize;
pub mod fix;
pub mod history;
pub mod info;
pub mod install;
pub mod language;
pub mod list;
pub mod purge;
pub mod redo;
pub mod refresh;
pub mod remove;
pub mod repo;
pub mod run;
pub mod search;
pub mod self_uninstall;
pub mod status;
pub mod undo;
pub mod update;

pub use build::cmd_build;
pub use cleanup::cmd_cleanup;
pub use config::cmd_config;
pub use customize::cmd_customize;
pub use fix::cmd_fix_locks;
pub use history::{cmd_history, cmd_history_show};
pub use info::cmd_info;
pub use install::cmd_install;
pub use language::cmd_language;
pub use list::cmd_list;
pub use purge::cmd_purge;
pub use redo::cmd_redo;
pub use refresh::cmd_refresh;
pub use remove::cmd_remove;
pub use repo::cmd_repo;
pub use run::run as cmd_run;
pub use search::cmd_search;
pub use self_uninstall::cmd_self_uninstall;
pub use status::cmd_status;
pub use undo::cmd_undo;
pub use update::cmd_update;

pub mod worker;
pub use worker::execute as cmd_worker;

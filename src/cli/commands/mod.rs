//! Command handlers for the ii package manager
//!
//! This module contains all command handlers for the CLI, organized by functionality.

pub mod app_config;
pub mod build;
pub mod cleanup;
pub mod cross;
pub mod history;
pub mod install;
pub mod list;
pub mod purge;
pub mod redo;
pub mod refresh;
pub mod remove;
pub mod repo;
pub mod ru;
pub mod run;
pub mod search;
pub mod self_uninstall;
pub mod tar;
pub mod undo;
pub mod update;
pub mod version;

pub use app_config::cmd_app_config;
pub use build::cmd_build;
pub use cleanup::cmd_cleanup;
pub use cross::cmd_cross;
pub use history::{cmd_history, cmd_history_show};
pub use install::cmd_install;
pub use list::cmd_list;
pub use purge::cmd_purge;
pub use redo::cmd_redo;
pub use refresh::cmd_refresh;
pub use remove::cmd_remove;
pub use repo::cmd_repo;
pub use ru::cmd_ru;
pub use run::run as cmd_run;
pub use search::cmd_search;
pub use self_uninstall::cmd_self_uninstall;
pub use tar::cmd_tar;
pub use undo::cmd_undo;
pub use update::cmd_update;
pub use version::cmd_version;

pub mod worker;
pub use worker::execute as cmd_worker;

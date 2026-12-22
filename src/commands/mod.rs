//! The command handlers reached from main.rs. Each file implements one CLI command.
//! Shared work belongs in core, so commands do not need to call one another.

pub mod add;
pub mod branch;
pub mod commit;
pub mod config;
pub mod diff;
pub mod log;
pub mod merge;
pub mod rebase;
pub mod reset;
pub mod restore;
pub mod rm;
pub mod start;
pub mod status;
pub mod switch;
pub mod tag;

//! Shared version-control logic: stored content, snapshots, staging, and working files.
//! Keep reusable operations here; command modules handle arguments and messages.

pub mod checkout;
pub mod commit;
pub mod config;
pub mod fs;
pub mod graph;
pub mod identity;
pub mod ignore;
pub mod index;
pub mod merge;
pub mod objects;
pub mod refs;
pub mod tree;
pub mod worktree;

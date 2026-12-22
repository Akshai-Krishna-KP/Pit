//! Shared building blocks for Pit. Commands use these modules instead of calling each other.
//! Repository paths live here so callers agree on where the .pit files belong.

use std::path::{Path, PathBuf};

pub mod commands;
pub mod core;

pub const PIT_DIR: &str = ".pit";

/// The paths a command needs to find stored objects, branch pointers, and staged files.
pub struct RepoPaths {
    pub root: PathBuf,
    pub pit_dir: PathBuf,
    pub objects_dir: PathBuf,
    pub refs_dir: PathBuf,
    pub heads_dir: PathBuf,
    pub head_file: PathBuf,
    pub index_file: PathBuf,
    pub config_file: PathBuf,
}

impl RepoPaths {

    /// Use the current directory as the repository root.
    pub fn open() -> Self {
        Self::from_root(Path::new("."))
    }

    /// Build the metadata paths under the supplied root. This only creates path values, not files.
    pub fn from_root(root: &Path) -> Self {
        let pit_dir = root.join(PIT_DIR);
        let refs_dir = pit_dir.join("refs");
        Self {
            root: root.to_path_buf(),
            objects_dir: pit_dir.join("objects"),
            heads_dir: refs_dir.join("heads"),
            head_file: pit_dir.join("HEAD"),
            index_file: pit_dir.join("index"),
            config_file: pit_dir.join("config"),
            refs_dir,
            pit_dir,
        }
    }
}

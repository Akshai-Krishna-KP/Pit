use std::path::{Path, PathBuf};

pub mod commands;
pub mod core;

pub const PIT_DIR: &str = ".pit";

/// Centralized, cross-platform paths for a Pit repository.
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
    /// Builds all repository paths relative to the current directory.
    pub fn open() -> Self {
        Self::from_root(Path::new("."))
    }

    /// Builds all repository paths from an explicit repo root (cross-platform via `.join()`).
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
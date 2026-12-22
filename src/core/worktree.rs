use std::fs;
use std::path::Path;

use crate::core::fs::{remove_empty_parents, write_bytes};
use crate::core::objects::read_blob;
use crate::core::tree::TreeMap;

/// Restores a blob and its mode in the working tree.
pub fn write_blob(
    objects_dir: &Path,
    path: &Path,
    mode: u32,
    sha1: [u8; 20],
) -> Result<(), String> {
    write_bytes(path, &read_blob(objects_dir, sha1)?, mode)
}

/// Applies tree changes without checking for local changes or updating the index.
/// `overwrite` also rewrites unchanged entries, as required by hard reset.
pub fn apply_tree(
    objects_dir: &Path,
    current: &TreeMap,
    target: &TreeMap,
    overwrite: bool,
) -> Result<(), String> {
    for path in current.keys() {
        if !target.contains_key(path) {
            let disk_path = Path::new(path);
            if disk_path.exists() {
                fs::remove_file(disk_path)
                    .map_err(|e| format!("Failed to remove '{path}': {e}"))?;
                remove_empty_parents(disk_path);
            }
        }
    }
    for (path, &(mode, sha1)) in target {
        let disk_path = Path::new(path);
        if !overwrite && current.get(path) == Some(&(mode, sha1)) && disk_path.exists() {
            continue;
        }
        write_blob(objects_dir, disk_path, mode, sha1)?;
    }
    Ok(())
}

//! Apply stored file versions to the working directory. Callers handle safety checks and index updates.

use std::fs;
use std::path::Path;

use crate::core::fs::{remove_empty_parents, write_bytes};
use crate::core::objects::read_blob;
use crate::core::tree::TreeMap;

/// Read a stored blob, then write its bytes and executable permission to the requested path.
pub fn write_blob(
    objects_dir: &Path,
    path: &Path,
    mode: u32,
    sha1: [u8; 20],
) -> Result<(), String> {
    write_bytes(path, &read_blob(objects_dir, sha1)?, mode)
}

/// Remove paths missing from the target, then write its new or changed files.
/// With overwrite enabled, also rewrite unchanged entries to discard local edits,
/// as hard reset requires. This function does not protect local changes or save an index.
pub fn apply_tree(
    objects_dir: &Path,
    current: &TreeMap,
    target: &TreeMap,
    overwrite: bool,
) -> Result<(), String> {
    // A tracked file removed in the target should also disappear from the working directory.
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
    // Reuse unchanged files unless the caller explicitly asks to overwrite them.
    for (path, &(mode, sha1)) in target {
        let disk_path = Path::new(path);
        if !overwrite && current.get(path) == Some(&(mode, sha1)) && disk_path.exists() {
            continue;
        }
        // Missing files are restored too, even when their committed object ID did not change.
        write_blob(objects_dir, disk_path, mode, sha1)?;
    }
    Ok(())
}

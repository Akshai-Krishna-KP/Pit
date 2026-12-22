use std::fs;
use std::path::Path;
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;

use crate::RepoPaths;
use crate::core::tree::load_tree_map;
use crate::core::index::{Index, IndexEntry};
use crate::core::objects::{read_object, ObjectType};

/// Writes raw bytes to `path` (creating parent dirs) and sets Unix permissions (`0o755` / `0o644`).
pub fn write_bytes(path: &Path, content: &[u8], mode: u32) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
        }
    }
    fs::write(path, content)
        .map_err(|e| format!("Failed to write '{}': {e}", path.display()))?;

    let perm = if mode == 0o100755 { 0o755 } else { 0o644 };
    fs::set_permissions(path, fs::Permissions::from_mode(perm))
        .map_err(|e| format!("Failed to set permissions on '{}': {e}", path.display()))?;

    Ok(())
}

/// Reads a blob object from `.pit/objects/` and writes it to `path`.
pub fn write_blob(objects_dir: &Path, path: &Path, mode: u32, sha1: [u8; 20]) -> Result<(), String> {
    let (obj_type, content) = read_object(objects_dir, &hex::encode(sha1))?;
    if obj_type != ObjectType::Blob {
        return Err(format!("Expected blob object for '{}'", path.display()));
    }
    write_bytes(path, &content, mode)
}

/// Deletes empty parent directories left behind after removing a file (stops at repo root).
pub fn remove_empty_parents(path: &Path) {
    let mut current = path.parent();
    while let Some(dir) = current {
        if dir.as_os_str().is_empty() || dir == Path::new(".") {
            break;
        }
        if fs::remove_dir(dir).is_err() {
            break;
        }
        current = dir.parent();
    }
}

/// Switches the working tree and `.pit/index` from `current_commit` to `target_commit`.
/// Runs safety checks before modifying a single file on disk.
pub fn checkout_commit(
    repo: &RepoPaths,
    current_commit: Option<&str>,
    target_commit: &str,
) -> Result<(), String> {
    let current_files = load_tree_map(&repo.objects_dir, current_commit)?;
    let target_files = load_tree_map(&repo.objects_dir, Some(target_commit))?;

    let index = Index::load(&repo.index_file)?;
    let index_map: BTreeMap<&str, &IndexEntry> = index
        .entries
        .iter()
        .filter(|e| e.stage() == 0)
        .map(|e| (e.path.as_str(), e))
        .collect();

    // Safety check: block overwriting staged/unstaged/untracked files
    for (path, cur_val) in &current_files {
        if target_files.get(path) == Some(cur_val) {
            continue;
        }
        if let Some(entry) = index_map.get(path.as_str()) {
            if &(entry.mode, entry.sha1) != cur_val {
                return Err(format!(
                    "Your staged changes to '{path}' would be overwritten. Commit or unstage them first."
                ));
            }
            let disk_path = Path::new(path);
            if disk_path.exists() && !entry.matches_disk(disk_path)? {
                return Err(format!(
                    "Your local changes to '{path}' would be overwritten. Commit or discard them first."
                ));
            }
        }
    }

    for path in target_files.keys() {
        if !index_map.contains_key(path.as_str()) && Path::new(path).exists() {
            return Err(format!(
                "Untracked working tree file '{path}' would be overwritten. Move or remove it first."
            ));
        }
    }

    // Remove deleted files and empty folders
    for path in current_files.keys() {
        if !target_files.contains_key(path) {
            let disk_path = Path::new(path);
            if disk_path.exists() {
                fs::remove_file(disk_path)
                    .map_err(|e| format!("Failed to remove '{path}': {e}"))?;
                remove_empty_parents(disk_path);
            }
        }
    }

    // Write new/changed blobs
    for (path, &(mode, sha1)) in &target_files {
        let disk_path = Path::new(path);
        if current_files.get(path) == Some(&(mode, sha1)) && disk_path.exists() {
            continue;
        }
        write_blob(&repo.objects_dir, disk_path, mode, sha1)?;
    }

    // Rebuild .pit/index to match target_files
    let mut new_index = Index::default();
    for (path, &(_, sha1)) in &target_files {
        new_index.upsert(IndexEntry::from_file(Path::new(path), sha1)?);
    }
    new_index.save(&repo.index_file)?;

    Ok(())
}

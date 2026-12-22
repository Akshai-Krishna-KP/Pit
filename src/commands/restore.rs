use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::RepoPaths;
use crate::core::fs::normalize_path;
use crate::core::index::{Index, IndexEntry};
use crate::core::objects::{read_object, ObjectType};
use crate::core::refs::resolve_head;
use crate::core::tree::{flatten_tree, read_commit_tree};

/// Writes a blob object from `.pit/objects/` to `disk_path` and sets its mode.
fn write_blob_to_disk(
    objects_dir: &Path,
    disk_path: &Path,
    mode: u32,
    sha1: [u8; 20],
) -> Result<(), String> {
    let (obj_type, content) = read_object(objects_dir, &hex::encode(sha1))?;
    if obj_type != ObjectType::Blob {
        return Err(format!("Expected blob object for '{}'", disk_path.display()));
    }

    if let Some(parent) = disk_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
        }
    }

    fs::write(disk_path, &content)
        .map_err(|e| format!("Failed to write '{}': {e}", disk_path.display()))?;

    let perm = if mode == 0o100755 { 0o755 } else { 0o644 };
    fs::set_permissions(disk_path, fs::Permissions::from_mode(perm))
        .map_err(|e| format!("Failed to set permissions on '{}': {e}", disk_path.display()))?;

    Ok(())
}

/// Restores working-tree files from `.pit/index`, or unstages files from `HEAD` with `--staged`.
pub fn run(files: &[String], staged: bool) -> Result<(), String> {
    if files.is_empty() {
        return Err("No files specified".to_string());
    }

    let repo = RepoPaths::open();
    let mut index = Index::load(&repo.index_file)?;

    if staged {
        // Mode 1: `pit restore --staged <files...>` (restore index from HEAD; disk untouched)
        let (_, head_commit) = resolve_head(&repo.pit_dir)?;
        let mut head_files: BTreeMap<String, (u32, [u8; 20])> = BTreeMap::new();
        if let Some(commit_hex) = &head_commit {
            let tree_hex = read_commit_tree(&repo.objects_dir, commit_hex)?;
            flatten_tree(&repo.objects_dir, &tree_hex, "", &mut head_files)?;
        }

        for file in files {
            let norm = normalize_path(Path::new(file));
            if let Some(&(mode, sha1)) = head_files.get(&norm) {
                // Zero out stat cache fields so `pit status` always compares the real hash on disk
                let entry = IndexEntry {
                    ctime_sec: 0,
                    ctime_nsec: 0,
                    mtime_sec: 0,
                    mtime_nsec: 0,
                    dev: 0,
                    ino: 0,
                    mode,
                    uid: 0,
                    gid: 0,
                    file_size: 0,
                    sha1,
                    flags: norm.len().min(0x0FFF) as u16,
                    path: norm,
                };
                index.upsert(entry);
            } else if index.entries.iter().any(|e| e.path == norm) {
                // Newly staged file (not in HEAD) -> unstage by removing from index
                index.remove(&norm);
            } else {
                return Err(format!("pathspec '{norm}' did not match any staged or committed files"));
            }
        }

        index.save(&repo.index_file)?;
    } else {
        // Mode 2: `pit restore <files...>` (restore working tree from `.pit/index`)
        for file in files {
            let disk_path = Path::new(file);
            let norm = normalize_path(disk_path);

            let Some(entry) = index.entries.iter().find(|e| e.path == norm && e.stage() == 0) else {
                return Err(format!("pathspec '{norm}' did not match any tracked files"));
            };

            write_blob_to_disk(&repo.objects_dir, disk_path, entry.mode, entry.sha1)?;
        }
    }

    Ok(())
}

//! Restore selected working files or remove their staged changes.

use std::path::Path;

use crate::RepoPaths;
use crate::core::fs::normalize_path;
use crate::core::index::{Index, IndexEntry};
use crate::core::refs::resolve_head;
use crate::core::tree::load_tree_map;
use crate::core::worktree::write_blob;

/// Normally copy staged versions back to disk. With --staged, copy HEAD
/// versions into the index instead, leaving working files alone.
pub fn run(files: &[String], staged: bool) -> Result<(), String> {
    if files.is_empty() {
        return Err("No files specified".to_string());
    }

    let repo = RepoPaths::open();
    let mut index = Index::load(&repo.index_file)?;

    // Unstaging uses the last committed snapshot as its source.
    if staged {
        let (_, head_commit) = resolve_head(&repo.pit_dir)?;
        let head_files = load_tree_map(&repo.objects_dir, head_commit.as_deref())?;

        for file in files {
            let norm = normalize_path(Path::new(file));
            if let Some(&(mode, sha1)) = head_files.get(&norm) {
                // Do not reuse disk stats: the staged version may differ from the current file.
                let entry = IndexEntry::from_object(&norm, mode, sha1, 0);
                index.upsert(entry);
            } else if index.entries.iter().any(|e| e.path == norm) {
                // A newly added file has no HEAD version, so unstaging removes its index entry.
                index.remove(&norm);
            } else {
                return Err(format!(
                    "pathspec '{norm}' did not match any staged or committed files"
                ));
            }
        }

        index.save(&repo.index_file)?;
    } else {
        // Normal restore writes the stage-zero version, which is the ordinary staged file.
        for file in files {
            let disk_path = Path::new(file);
            let norm = normalize_path(disk_path);

            let Some(entry) = index
                .entries
                .iter()
                .find(|e| e.path == norm && e.stage() == 0)
            else {
                return Err(format!("pathspec '{norm}' did not match any tracked files"));
            };

            write_blob(&repo.objects_dir, disk_path, entry.mode, entry.sha1)?;
        }
    }

    Ok(())
}

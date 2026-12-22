use std::path::Path;

use crate::RepoPaths;
use crate::core::fs::normalize_path;
use crate::core::index::{Index, IndexEntry};
use crate::core::refs::resolve_head;
use crate::core::tree::load_tree_map;
use crate::core::worktree::write_blob;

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
        let head_files = load_tree_map(&repo.objects_dir, head_commit.as_deref())?;

        for file in files {
            let norm = normalize_path(Path::new(file));
            if let Some(&(mode, sha1)) = head_files.get(&norm) {
                // Zero out stat cache fields so `pit status` always compares the real hash on disk
                let entry = IndexEntry::from_object(&norm, mode, sha1, 0);
                index.upsert(entry);
            } else if index.entries.iter().any(|e| e.path == norm) {
                // Newly staged file (not in HEAD) -> unstage by removing from index
                index.remove(&norm);
            } else {
                return Err(format!(
                    "pathspec '{norm}' did not match any staged or committed files"
                ));
            }
        }

        index.save(&repo.index_file)?;
    } else {
        // Mode 2: `pit restore <files...>` (restore working tree from `.pit/index`)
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

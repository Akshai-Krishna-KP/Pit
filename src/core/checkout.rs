use std::path::Path;

use crate::RepoPaths;
use crate::core::index::Index;
use crate::core::tree::load_tree_map;
use crate::core::worktree::apply_tree;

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
    let index_map = index.stage_zero();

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

    apply_tree(&repo.objects_dir, &current_files, &target_files, false)?;

    // Rebuild .pit/index to match target_files
    Index::from_worktree(&target_files)?.save(&repo.index_file)?;

    Ok(())
}

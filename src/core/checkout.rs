//! Move between snapshots while checking for local work that would be overwritten.

use std::path::Path;

use crate::RepoPaths;
use crate::core::index::Index;
use crate::core::tree::load_tree_map;
use crate::core::worktree::apply_tree;

/// Load the old snapshot, target snapshot, and staging index before changing files.
/// Check affected tracked paths for staged or working edits, and reject untracked
/// files that would be overwritten. Then apply the target and rebuild its index.
pub fn checkout_commit(
    repo: &RepoPaths,
    current_commit: Option<&str>,
    target_commit: &str,
) -> Result<(), String> {
    // Flatten both snapshots so files can be compared by path, mode, and object ID.
    let current_files = load_tree_map(&repo.objects_dir, current_commit)?;
    let target_files = load_tree_map(&repo.objects_dir, Some(target_commit))?;

    let index = Index::load(&repo.index_file)?;
    let index_map = index.stage_zero();

    // Only paths whose committed version changes need these staged and working-file checks.
    for (path, cur_val) in &current_files {
        if target_files.get(path) == Some(cur_val) {
            continue;
        }
        if let Some(entry) = index_map.get(path.as_str()) {
            // A staged version different from HEAD must not be silently replaced.
            if &(entry.mode, entry.sha1) != cur_val {
                return Err(format!(
                    "Your staged changes to '{path}' would be overwritten. Commit or unstage them first."
                ));
            }
            // The working file can also contain edits that have not been staged yet.
            let disk_path = Path::new(path);
            if disk_path.exists() && !entry.matches_disk(disk_path)? {
                return Err(format!(
                    "Your local changes to '{path}' would be overwritten. Commit or discard them first."
                ));
            }
        }
    }

    // An existing path outside the index belongs to the user, not this checkout.
    for path in target_files.keys() {
        if !index_map.contains_key(path.as_str()) && Path::new(path).exists() {
            return Err(format!(
                "Untracked working tree file '{path}' would be overwritten. Move or remove it first."
            ));
        }
    }

    // The checks above are finished. File changes start here.
    apply_tree(&repo.objects_dir, &current_files, &target_files, false)?;

    // Record the target blob IDs together with metadata from the resulting working files.
    Index::from_worktree(&target_files)?.save(&repo.index_file)?;

    Ok(())
}

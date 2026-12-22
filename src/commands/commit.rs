//! Turn the staged files into a saved snapshot and advance HEAD.

use crate::RepoPaths;
use crate::core::commit::{Commit, read_commit};
use crate::core::identity::current_identity;
use crate::core::index::Index;
use crate::core::refs::{resolve_head, update_head_ref};
use crate::core::tree::write_tree_from_map;

/// Build a tree from the index and save a commit describing that snapshot.
/// Use the previous HEAD as its parent, then move the branch or detached HEAD.
/// Files changed on disk after staging are not included automatically.
pub fn run(message: &str) -> Result<(), String> {
    let repo = RepoPaths::open();

    let index = Index::load(&repo.index_file)?;
    if index.entries.is_empty() {
        return Err("Nothign to commit (empty index)".to_string());
    }

    // Reject unresolved index entries, then save the staged folder structure as tree objects.
    let staged_tree = index.to_tree_map()?;
    let root_tree_hex = hex::encode(write_tree_from_map(&repo.objects_dir, &staged_tree)?);

    let (head_ref, parent_hash) = resolve_head(&repo.pit_dir)?;

    // Avoid saving another commit when the staged snapshot matches its parent.
    if let Some(parent) = &parent_hash {
        let parent_tree = read_commit(&repo.objects_dir, parent)?.tree;
        if parent_tree == root_tree_hex {
            return Err("nothing to commit, working tree clean".to_string());
        }
    }

    // Record who made the snapshot, its parent, and the supplied message.
    let identity = current_identity(&repo.pit_dir)?;
    let commit_hex = Commit {
        tree: root_tree_hex,
        parents: parent_hash.into_iter().collect(),
        author: identity.clone(),
        committer: identity,
        message: message.to_string(),
    }
    .write(&repo.objects_dir)?;

    // Publish the new commit by moving the pointer HEAD uses.
    update_head_ref(&repo.pit_dir, head_ref.as_deref(), &commit_hex)?;
    match head_ref {
        Some(ref_rel) => println!("[{ref_rel} {short}] {message}", short = &commit_hex[..7]),
        None => println!(
            "[detached HEAD {short}] {message}",
            short = &commit_hex[..7]
        ),
    }

    Ok(())
}

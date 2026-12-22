use crate::RepoPaths;
use crate::core::commit::{Commit, read_commit};
use crate::core::identity::current_identity;
use crate::core::index::Index;
use crate::core::refs::{resolve_head, update_head_ref};
use crate::core::tree::write_tree_from_map;

// Read staging area (.pit/index)
// Build tree object and save them in object
// Tree format: tree <length>\0<entry1>entry2>..
// Entry format: <mode> <filename>\0<raw_sha1_bytes>
// Find the parent commit if exists
//      READ .pit/HEAD
// Build commit object and save it to object
// Commit Object:-
//      commit <byte_length>\0tree <root_tree_40_hex>
//      parent <parent_commit_40_hex>
//      author Your Name <you@example.com> 1797532113 +0530
//      committer Your Name <you@example.com> 1797532113 +0530
//      Your commit message
// Write the new commit's hash_hex into wherever HEAD is pointed at.
pub fn run(message: &str) -> Result<(), String> {
    let repo = RepoPaths::open();

    // Load staging are
    let index = Index::load(&repo.index_file)?;
    if index.entries.is_empty() {
        return Err("Nothign to commit (empty index)".to_string());
    }

    let staged_tree = index.to_tree_map()?;
    let root_tree_hex = hex::encode(write_tree_from_map(&repo.objects_dir, &staged_tree)?);

    // Resolve HEAD and optional parent commit
    let (head_ref, parent_hash) = resolve_head(&repo.pit_dir)?;

    // Prevent empty commits (same tree as parent commit)
    if let Some(parent) = &parent_hash {
        let parent_tree = read_commit(&repo.objects_dir, parent)?.tree;
        if parent_tree == root_tree_hex {
            return Err("nothing to commit, working tree clean".to_string());
        }
    }

    let identity = current_identity(&repo.pit_dir)?;
    let commit_hex = Commit {
        tree: root_tree_hex,
        parents: parent_hash.into_iter().collect(),
        author: identity.clone(),
        committer: identity,
        message: message.to_string(),
    }
    .write(&repo.objects_dir)?;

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

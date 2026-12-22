//! Combine another branch with the current branch using shared snapshot helpers.

use std::path::Path;

use crate::RepoPaths;
use crate::core::checkout::checkout_commit;
use crate::core::commit::Commit;
use crate::core::fs::write_bytes;
use crate::core::graph::{all_ancestors, find_merge_base};
use crate::core::identity::current_identity;
use crate::core::index::{Index, IndexEntry};
use crate::core::merge::{MergeResult, merge_maps};
use crate::core::objects::read_blob;
use crate::core::refs::{read_branch, resolve_head, update_head_ref};
use crate::core::tree::{load_tree_map, write_tree_from_map};
use crate::core::worktree::apply_tree;

/// Handle unchanged and fast-forward histories before attempting a three-way merge.
/// Compare both tips against a common ancestor, apply clean results, and record
/// conflicts in the index. A clean merge saves a commit with both tips as parents.
pub fn run(branch_name: &str) -> Result<(), String> {
    let repo = RepoPaths::open();
    let (head_ref, head_commit) = resolve_head(&repo.pit_dir)?;
    let Some(ours) = head_commit else {
        return Err("Cannot merge before the first commit".to_string());
    };
    let theirs = read_branch(&repo.pit_dir, branch_name)?;

    // Matching tips, or a tip already in our history, need no new commit.
    if ours == theirs {
        println!("Already up to date.");
        return Ok(());
    }

    let ours_ancestors = all_ancestors(&repo.objects_dir, &ours)?;
    if ours_ancestors.contains(&theirs) {
        println!("Already up to date.");
        return Ok(());
    }

    // If our tip is in their history, move forward to their existing snapshot.
    let theirs_ancestors = all_ancestors(&repo.objects_dir, &theirs)?;
    if theirs_ancestors.contains(&ours) {
        checkout_commit(&repo, Some(&ours), &theirs)?;
        update_head_ref(&repo.pit_dir, head_ref.as_deref(), &theirs)?;
        println!("Fast-forward {}..{}", &ours[..7], &theirs[..7]);
        return Ok(());
    }

    // For diverged histories, compare base, ours, and theirs path by path.
    let base = find_merge_base(&repo.objects_dir, &ours_ancestors, &theirs)?;
    let base_map = load_tree_map(&repo.objects_dir, base.as_deref())?;
    let ours_map = load_tree_map(&repo.objects_dir, Some(&ours))?;
    let theirs_map = load_tree_map(&repo.objects_dir, Some(&theirs))?;

    let MergeResult { merged, conflicts } = merge_maps(&base_map, &ours_map, &theirs_map);
    let mut conflict_entries = Vec::new();
    // Keep available conflict versions: stage 1 is base, 2 is ours, and 3 is theirs.
    for (path, conflict) in &conflicts {
        for (stage, entry) in [(1, conflict.base), (2, conflict.ours), (3, conflict.theirs)] {
            if let Some((mode, sha1)) = entry {
                conflict_entries.push(IndexEntry::from_object(path, mode, sha1, stage));
            }
        }

        // When both sides have file contents, place their versions between conflict markers.
        if let (Some((mode, ours_sha)), Some((_, theirs_sha))) = (conflict.ours, conflict.theirs) {
            let ours_bytes = read_blob(&repo.objects_dir, ours_sha)?;
            let theirs_bytes = read_blob(&repo.objects_dir, theirs_sha)?;
            let mut content = Vec::new();
            content.extend_from_slice(b"<<<<<<< HEAD\n");
            content.extend_from_slice(&ours_bytes);
            if !ours_bytes.ends_with(b"\n") {
                content.push(b'\n');
            }
            content.extend_from_slice(b"=======\n");
            content.extend_from_slice(&theirs_bytes);
            if !theirs_bytes.ends_with(b"\n") {
                content.push(b'\n');
            }
            content.extend_from_slice(format!(">>>>>>> {branch_name}\n").as_bytes());
            write_bytes(Path::new(path), &content, mode)?;
        }
    }

    // Exclude conflict paths so applying clean files does not remove the markers just written.
    let mut clean_current = ours_map;
    clean_current.retain(|path, _| !conflicts.contains_key(path));
    apply_tree(&repo.objects_dir, &clean_current, &merged, false)?;

    // Save the clean entries and conflict stages, then stop before creating a merge commit.
    if !conflicts.is_empty() {
        let mut index = Index::from_worktree(&merged)?;
        for entry in conflict_entries {
            index.entries.push(entry);
        }
        index.save(&repo.index_file)?;

        for path in conflicts.keys() {
            eprintln!("CONFLICT (content): Merge conflict in {path}");
        }
        return Err("Automatic merge failed; fix conflicts and commit the result.".to_string());
    }

    // With no conflicts, save the merged snapshot and a commit joining both histories.
    let root_tree_hex = hex::encode(write_tree_from_map(&repo.objects_dir, &merged)?);

    let identity = current_identity(&repo.pit_dir)?;
    let commit_hex = Commit {
        tree: root_tree_hex,
        parents: vec![ours, theirs],
        author: identity.clone(),
        committer: identity,
        message: format!("Merge branch '{branch_name}'\n"),
    }
    .write(&repo.objects_dir)?;

    Index::from_worktree(&merged)?.save(&repo.index_file)?;

    update_head_ref(&repo.pit_dir, head_ref.as_deref(), &commit_hex)?;
    println!("Merge made commit {}", &commit_hex[..7]);

    Ok(())
}

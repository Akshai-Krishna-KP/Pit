//! Replay first-parent commits onto another local branch.

use crate::RepoPaths;
use crate::core::checkout::checkout_commit;
use crate::core::commit::{Commit, read_commit};
use crate::core::graph::{all_ancestors, collect_commits_since, find_merge_base};
use crate::core::identity::current_identity;
use crate::core::merge::{MergeResult, merge_maps};
use crate::core::refs::{read_branch, resolve_head, update_head_ref};
use crate::core::tree::{load_tree_map, write_tree_from_map};

/// Find commits after the common ancestor and replay them oldest first.
/// Each replay compares the original parent and commit against the new parent.
/// Write replacement commits first; update working files and HEAD only after
/// all replays succeed. Conflicts return an error without a resumable rebase state.
pub fn run(onto_branch: &str) -> Result<(), String> {
    let repo = RepoPaths::open();
    let (head_ref, head_commit) = resolve_head(&repo.pit_dir)?;
    let Some(ours) = head_commit else {
        return Err("Cannot rebase before the first commit".to_string());
    };
    let onto = read_branch(&repo.pit_dir, onto_branch)?;

    // No replay is needed when the target is already part of our history.
    if ours == onto {
        println!("Current branch is up to date.");
        return Ok(());
    }

    let ours_ancestors = all_ancestors(&repo.objects_dir, &ours)?;
    if ours_ancestors.contains(&onto) {
        println!("Current branch is up to date.");
        return Ok(());
    }

    // If the target already contains our tip, check it out directly as a fast-forward.
    let onto_ancestors = all_ancestors(&repo.objects_dir, &onto)?;
    if onto_ancestors.contains(&ours) {
        checkout_commit(&repo, Some(&ours), &onto)?;
        update_head_ref(&repo.pit_dir, head_ref.as_deref(), &onto)?;
        println!("Fast-forwarded to {onto_branch}.");
        return Ok(());
    }

    // Diverged histories need a shared starting point before we can collect commits to replay.
    let Some(base) = find_merge_base(&repo.objects_dir, &ours_ancestors, &onto)? else {
        return Err("No common ancestor found between branches".to_string());
    };

    let to_replay = collect_commits_since(&repo.objects_dir, &ours, &base)?;
    let mut current_parent = onto;

    // Replay one original change onto the newly built history.
    for commit_hex in &to_replay {
        let meta = read_commit(&repo.objects_dir, commit_hex)?;

        let base_map = load_tree_map(&repo.objects_dir, meta.parents.first().map(String::as_str))?;
        let ours_map = load_tree_map(&repo.objects_dir, Some(&current_parent))?;
        let theirs_map = load_tree_map(&repo.objects_dir, Some(commit_hex))?;

        // Use the shared three-way comparison; conflicting paths stop the replay.
        let MergeResult { merged, conflicts } = merge_maps(&base_map, &ours_map, &theirs_map);
        if !conflicts.is_empty() {
            return Err(format!(
                "Rebase stopped on conflict in commit {} ({})",
                &commit_hex[..7],
                conflicts.keys().cloned().collect::<Vec<_>>().join(", ")
            ));
        }

        // Preserve the original author and message, but record the current committer and new parent.
        let new_tree_hex = hex::encode(write_tree_from_map(&repo.objects_dir, &merged)?);
        current_parent = Commit {
            tree: new_tree_hex,
            parents: vec![current_parent],
            author: meta.author,
            committer: current_identity(&repo.pit_dir)?,
            message: meta.message,
        }
        .write(&repo.objects_dir)?;
    }

    // Only after every replay succeeds do we switch files and publish the new tip.
    checkout_commit(&repo, Some(&ours), &current_parent)?;
    update_head_ref(&repo.pit_dir, head_ref.as_deref(), &current_parent)?;
    println!(
        "Successfully rebased {} commit(s) onto '{onto_branch}'.",
        to_replay.len()
    );

    Ok(())
}

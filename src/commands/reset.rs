//! Move HEAD and optionally replace the staged snapshot and working files.

use crate::RepoPaths;
use crate::core::commit::read_commit;
use crate::core::index::Index;
use crate::core::refs::{read_branch, resolve_head, update_head_ref};
use crate::core::tree::load_tree_map;
use crate::core::worktree::apply_tree;

/// How far a reset reaches: only HEAD, HEAD plus index, or working files too.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResetMode {
    Soft,
    Mixed,
    Hard,
}

/// Resolve HEAD, HEAD~N, a local branch, or a commit object ID.
/// HEAD~N walks first parents, so a merge follows its first parent too.
fn resolve_target(
    repo: &RepoPaths,
    target: &str,
    head_commit: Option<&str>,
) -> Result<String, String> {
    if target == "HEAD" {
        return head_commit
            .map(|s| s.to_string())
            .ok_or_else(|| "HEAD has no commits yet".to_string());
    }

    if let Some(n_str) = target.strip_prefix("HEAD~") {
        let steps: usize = n_str
            .parse()
            .map_err(|_| format!("Invalid revision '{target}'"))?;
        let mut current = head_commit
            .map(|s| s.to_string())
            .ok_or_else(|| "HEAD has no commits yet".to_string())?;

        for _ in 0..steps {
            let parents = read_commit(&repo.objects_dir, &current)?.parents;
            current = parents
                .into_iter()
                .next()
                .ok_or_else(|| format!("Cannot resolve '{target}': reached root commit"))?;
        }
        return Ok(current);
    }

    if let Ok(hash) = read_branch(&repo.pit_dir, target) {
        return Ok(hash);
    }

    read_commit(&repo.objects_dir, target)?;
    Ok(target.to_string())
}

/// Choose how much to reset: soft moves HEAD, mixed also replaces the index,
/// and hard also replaces tracked working files, discarding local changes.
/// The HEAD update happens before the index and working-file updates.
pub fn run(target: &str, soft: bool, hard: bool) -> Result<(), String> {
    let mode = if soft {
        ResetMode::Soft
    } else if hard {
        ResetMode::Hard
    } else {
        ResetMode::Mixed
    };

    let repo = RepoPaths::open();
    let (head_ref, head_commit) = resolve_head(&repo.pit_dir)?;
    let target_commit = resolve_target(&repo, target, head_commit.as_deref())?;

    update_head_ref(&repo.pit_dir, head_ref.as_deref(), &target_commit)?;

    // Soft reset keeps both staged and working changes exactly where they are.
    if mode == ResetMode::Soft {
        println!("HEAD is now at {} (soft)", &target_commit[..7]);
        return Ok(());
    }

    let target_files = load_tree_map(&repo.objects_dir, Some(&target_commit))?;

    // Mixed reset replaces staged entries, leaving disk files alone. Cached file stats start empty.
    if mode == ResetMode::Mixed {
        let mut new_index = Index::from_tree(&target_files);
        new_index.save(&repo.index_file)?;
        println!("HEAD is now at {} (mixed)", &target_commit[..7]);
        return Ok(());
    }

    // Hard reset applies the target snapshot to disk, then records fresh file details.
    let current_files = load_tree_map(&repo.objects_dir, head_commit.as_deref())?;

    apply_tree(&repo.objects_dir, &current_files, &target_files, true)?;
    Index::from_worktree(&target_files)?.save(&repo.index_file)?;

    println!("HEAD is now at {}", &target_commit[..7]);
    Ok(())
}

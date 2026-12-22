use crate::RepoPaths;
use crate::core::commit::read_commit;
use crate::core::index::Index;
use crate::core::refs::{read_branch, resolve_head, update_head_ref};
use crate::core::tree::load_tree_map;
use crate::core::worktree::apply_tree;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResetMode {
    Soft,
    Mixed,
    Hard,
}

/// Resolves `HEAD`, `HEAD~N`, a local branch name, or a 40-char commit hash.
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

    // Try local branch name first
    if let Ok(hash) = read_branch(&repo.pit_dir, target) {
        return Ok(hash);
    }

    // Fall back to raw 40-char commit hash
    read_commit(&repo.objects_dir, target)?;
    Ok(target.to_string())
}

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

    // 1. Always move the branch pointer (or detached HEAD)
    update_head_ref(&repo.pit_dir, head_ref.as_deref(), &target_commit)?;

    if mode == ResetMode::Soft {
        println!("HEAD is now at {} (soft)", &target_commit[..7]);
        return Ok(());
    }

    let target_files = load_tree_map(&repo.objects_dir, Some(&target_commit))?;

    if mode == ResetMode::Mixed {
        // 2. Rebuild index from target tree with zeroed stat cache (disk untouched)
        let mut new_index = Index::from_tree(&target_files);
        new_index.save(&repo.index_file)?;
        println!("HEAD is now at {} (mixed)", &target_commit[..7]);
        return Ok(());
    }

    // Mode: Hard — update working tree AND rebuild index (discards local changes)
    let current_files = load_tree_map(&repo.objects_dir, head_commit.as_deref())?;

    apply_tree(&repo.objects_dir, &current_files, &target_files, true)?;
    Index::from_worktree(&target_files)?.save(&repo.index_file)?;

    println!("HEAD is now at {}", &target_commit[..7]);
    Ok(())
}

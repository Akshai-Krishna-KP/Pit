use std::fs;
use std::path::Path;

use crate::RepoPaths;
use crate::core::checkout::{remove_empty_parents, write_blob};
use crate::core::graph::read_parents;
use crate::core::index::{Index, IndexEntry};
use crate::core::objects::{ObjectType, read_object};
use crate::core::refs::{read_branch, resolve_head};
use crate::core::tree::load_tree_map;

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
            let parents = read_parents(&repo.objects_dir, &current)?;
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
    let (obj_type, _) = read_object(&repo.objects_dir, target)?;
    if obj_type != ObjectType::Commit {
        return Err(format!("Target '{target}' is not a commit"));
    }
    Ok(target.to_string())
}

fn update_head_ref(
    repo: &RepoPaths,
    head_ref: Option<&str>,
    commit_hex: &str,
) -> Result<(), String> {
    match head_ref {
        Some(ref_rel) => {
            let ref_path = repo.pit_dir.join(ref_rel);
            if let Some(parent) = ref_path.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("Failed to create ref dir: {e}"))?;
            }
            fs::write(&ref_path, format!("{commit_hex}\n"))
                .map_err(|e| format!("Failed to update ref '{ref_rel}': {e}"))?;
        }
        None => {
            fs::write(&repo.head_file, format!("{commit_hex}\n"))
                .map_err(|e| format!("Failed to update .pit/HEAD: {e}"))?;
        }
    }
    Ok(())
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
    update_head_ref(&repo, head_ref.as_deref(), &target_commit)?;

    if mode == ResetMode::Soft {
        println!("HEAD is now at {} (soft)", &target_commit[..7]);
        return Ok(());
    }

    let target_files = load_tree_map(&repo.objects_dir, Some(&target_commit))?;

    if mode == ResetMode::Mixed {
        // 2. Rebuild index from target tree with zeroed stat cache (disk untouched)
        let mut new_index = Index::default();
        for (path, &(file_mode, sha1)) in &target_files {
            new_index.upsert(IndexEntry {
                ctime_sec: 0,
                ctime_nsec: 0,
                mtime_sec: 0,
                mtime_nsec: 0,
                dev: 0,
                ino: 0,
                mode: file_mode,
                uid: 0,
                gid: 0,
                file_size: 0,
                sha1,
                flags: path.len().min(0x0FFF) as u16,
                path: path.clone(),
            });
        }
        new_index.save(&repo.index_file)?;
        println!("HEAD is now at {} (mixed)", &target_commit[..7]);
        return Ok(());
    }

    // Mode: Hard — update working tree AND rebuild index (discards local changes)
    let current_files = load_tree_map(&repo.objects_dir, head_commit.as_deref())?;

    for path in current_files.keys() {
        if !target_files.contains_key(path) {
            let disk_path = Path::new(path);
            if disk_path.exists() {
                fs::remove_file(disk_path)
                    .map_err(|e| format!("Failed to remove '{path}': {e}"))?;
                remove_empty_parents(disk_path);
            }
        }
    }

    let mut new_index = Index::default();
    for (path, &(file_mode, sha1)) in &target_files {
        let disk_path = Path::new(path);
        write_blob(&repo.objects_dir, disk_path, file_mode, sha1)?;
        new_index.upsert(IndexEntry::from_file(disk_path, sha1)?);
    }
    new_index.save(&repo.index_file)?;

    println!("HEAD is now at {}", &target_commit[..7]);
    Ok(())
}

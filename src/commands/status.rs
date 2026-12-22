//! Compare the last commit, staged files, and working files.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::RepoPaths;
use crate::core::fs::{collect_files, normalize_path};
use crate::core::index::Index;
use crate::core::refs::resolve_head;
use crate::core::tree::load_tree_map;

/// Report staged changes by comparing HEAD with the index, then find local
/// changes by comparing the index with disk. Files outside the index are untracked.
/// The comparisons here use ordinary stage-zero entries.
pub fn run() -> Result<(), String> {
    let repo = RepoPaths::open();

    let (head_ref, head_commit) = resolve_head(&repo.pit_dir)?;
    let head_label = match (&head_ref, &head_commit) {
        (Some(ref_rel), _) => {
            let branch = ref_rel.strip_prefix("refs/heads/").unwrap_or(ref_rel);
            format!("On branch {branch}")
        }
        (None, Some(hash)) => format!("HEAD detached at {}", &hash[..7]),
        (None, None) => "On unborn branch".to_string(),
    };

    // Load the committed snapshot; before the first commit it is an empty map.
    let head_files = load_tree_map(&repo.objects_dir, head_commit.as_deref())?;

    let index = Index::load(&repo.index_file)?;
    let index_map = index.stage_zero();

    // Walk visible working files using the shared ignore rules.
    let mut raw_paths: BTreeSet<PathBuf> = BTreeSet::new();
    collect_files(Path::new("."), &mut raw_paths)?;
    let working_files: BTreeSet<String> = raw_paths.iter().map(|p| normalize_path(p)).collect();

    // First comparison: additions, edits, and removals already staged for a commit.
    let mut staged: Vec<(&str, &str)> = Vec::new();
    for (&path, entry) in &index_map {
        match head_files.get(path) {
            None => staged.push(("new file", path)),
            Some(&(head_mode, head_sha1)) if head_mode != entry.mode || head_sha1 != entry.sha1 => {
                staged.push(("modified", path));
            }
            Some(_) => {}
        }
    }
    for path in head_files.keys() {
        if !index_map.contains_key(path.as_str()) {
            staged.push(("deleted", path.as_str()));
        }
    }
    staged.sort_by_key(|&(_, path)| path);

    // Second comparison: missing or changed files on disk. Cached stats can avoid reading unchanged files.
    let mut unstaged: Vec<(&str, &str)> = Vec::new();
    for (&path, entry) in &index_map {
        let disk_path = Path::new(path);
        if !disk_path.exists() {
            unstaged.push(("deleted", path));
        } else if !entry.matches_disk(disk_path)? {
            unstaged.push(("modified", path));
        }
    }
    // Files found on disk but absent from the ordinary index are shown separately.
    let untracked: Vec<&str> = working_files
        .iter()
        .filter(|p| !index_map.contains_key(p.as_str()))
        .map(|p| p.as_str())
        .collect();

    // Print only groups that contain changes, or a clean message when all groups are empty.
    println!("{head_label}");
    if head_commit.is_none() {
        println!("\n No commits yet");
    }

    if !staged.is_empty() {
        println!("\nChanges to be committed: ");
        for (label, path) in &staged {
            println!("  {label:<10}: {path}");
        }
    }

    if !unstaged.is_empty() {
        println!("\nChanges not staged for commit: ");
        for (label, path) in &unstaged {
            println!("  {label:<10}: {path}");
        }
    }

    if !untracked.is_empty() {
        println!("\nUntracked files:");
        for path in &untracked {
            println!("  {path}");
        }
    }

    if staged.is_empty() && unstaged.is_empty() && untracked.is_empty() {
        println!("nothing to commit, working tree clean");
    }

    Ok(())
}

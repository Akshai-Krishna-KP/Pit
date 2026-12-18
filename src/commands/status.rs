// Status work by 2 comparison

// HEAD Tree <-> Index
// In index, not in HEAD -> New File
// In both, but diff sha1 or mode -> modified
// In Head. not in index -> deleted
// If all both, nothing is shown for that file

// Index <-> Working Directory
// In index, not on disk -> deleted (unstaged)
// In both, content changed -> modified (unstaged)
// In disk, not in index -> untracked

use std::path::{Path, PathBuf};
use std::collections::{BTreeMap, BTreeSet};

use crate::RepoPaths;
use crate::core::refs::resolve_head;
use crate::core::index::{Index, IndexEntry};
use crate::core::fs::{collect_files, normalize_path};
use crate::core::tree::{flatten_tree, read_commit_tree};

pub fn run() -> Result<(), String> {
    let repo = RepoPaths::open();

    // Resolve HEAD and flatten it's tree
    let (head_ref, head_commit) = resolve_head(&repo.pit_dir)?;
    let head_label = match (&head_ref, &head_commit) {
        (Some(ref_rel), _) => {
            let branch = ref_rel.strip_prefix("refs/heads/").unwrap_or(ref_rel);
            format!("On branch {branch}")
        }
        (None, Some(hash)) => format!("HEAD detached at {}", &hash[..7]),
        (None, None) => "On unborn branch".to_string(),
    };

    let mut head_files: BTreeMap<String, (u32, [u8; 20])> = BTreeMap::new();
    if let Some(commit_hex) = &head_commit {
        let tree_hex = read_commit_tree(&repo.objects_dir, commit_hex)?;
        flatten_tree(&repo.objects_dir, &tree_hex, "", &mut head_files)?;
    }

    // load index into a map of path -> &IndexEntry (stage 0 only)
    let index = Index::load(&repo.index_file)?;
    let index_map: BTreeMap<&str, &IndexEntry> = index
        .entries
        .iter()
        .filter(|e| e.stage() == 0)
        .map(|e| (e.path.as_str(), e))
        .collect();

    // walk working directory and normalize paths
    let mut raw_paths: BTreeSet<PathBuf> = BTreeSet::new();
    collect_files(Path::new("."), &mut raw_paths)?;
    let working_files: BTreeSet<String> = raw_paths
        .iter()
        .map(|p| normalize_path(p))
        .collect();

    // --- Comparison 1: HEAD <-> Index (staged changes) ---
    let mut staged: Vec<(&str, &str)> = Vec::new();
    for (&path, entry) in &index_map {
        match head_files.get(path) {
            None => staged.push(("new file", path)),
            Some(&(head_mode, head_sha1))
            if head_mode != entry.mode || head_sha1 != entry.sha1 => {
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

    // --- Comparison 2: Index vs Working Dir (unstaged & untracked) ---
    let mut unstaged: Vec<(&str, &str)> = Vec::new();
    for (&path, entry) in &index_map {
        let disk_path = Path::new(path);
        if !disk_path.exists() {
            unstaged.push(("deleted", path));
        }
        else if !entry.matches_disk(disk_path)? {
            unstaged.push(("modified", path));
        }
    }
    let untracked: Vec<&str> = working_files
        .iter()
        .filter(|p| !index_map.contains_key(p.as_str()))
        .map(|p| p.as_str())
        .collect();

    // --- Print Output ---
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
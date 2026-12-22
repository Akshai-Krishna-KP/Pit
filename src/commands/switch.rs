use std::fs;
use std::path::Path;
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;

use crate::RepoPaths;
use crate::core::index::{Index, IndexEntry};
use crate::core::objects::{read_object, ObjectType};
use crate::core::tree::{flatten_tree, read_commit_tree};
use crate::core::refs::{create_branch, read_branch, resolve_head};

/// Deletes empty parent directories left behind after removing a file (stops at repo root).
fn remove_empty_parents(path: &Path) {
    let mut current = path.parent();
    while let Some(dir) = current {
        if dir.as_os_str().is_empty() || dir == Path::new(".") {
            break;
        }
        // `remove_dir` only succeeds when the directory is empty
        if fs::remove_dir(dir).is_err() {
            break;
        }
        current = dir.parent();
    }
}

/// Switches the working tree and `.pit/index` from `current_commit` to `target_commit`.
/// Runs safety checks before modifying a single file on disk.
fn checkout_commit(
    repo: &RepoPaths,
    current_commit: Option<&str>,
    target_commit: &str,
) -> Result<(), String> {
    // 1. Load current HEAD tree, target tree, and index
    let mut current_files: BTreeMap<String, (u32, [u8; 20])> = BTreeMap::new();
    if let Some(cur_hex) = current_commit {
        let tree_hex = read_commit_tree(&repo.objects_dir, cur_hex)?;
        flatten_tree(&repo.objects_dir, &tree_hex, "", &mut current_files)?;
    }

    let target_tree_hex = read_commit_tree(&repo.objects_dir, target_commit)?;
    let mut target_files: BTreeMap<String, (u32, [u8; 20])> = BTreeMap::new();
    flatten_tree(&repo.objects_dir, &target_tree_hex, "", &mut target_files)?;

    let index = Index::load(&repo.index_file)?;
    let index_map: BTreeMap<&str, &IndexEntry> = index
        .entries
        .iter()
        .filter(|e| e.stage() == 0)
        .map(|e| (e.path.as_str(), e))
        .collect();

    // 2. Safety check: abort if switching would overwrite/delete uncommitted or untracked files
    for (path, cur_val) in &current_files {
        let target_val = target_files.get(path);
        if target_val == Some(cur_val) {
            continue; // File is identical in both commits
        }

        if let Some(entry) = index_map.get(path.as_str()) {
            // Block staged modifications
            if &(entry.mode, entry.sha1) != cur_val {
                return Err(format!(
                    "Your staged changes to '{path}' would be overwritten by switch. Commit or unstage them first."
                ));
            }
            // Block unstaged modifications
            let disk_path = Path::new(path);
            if disk_path.exists() && !entry.matches_disk(disk_path)? {
                return Err(format!(
                    "Your local changes to '{path}' would be overwritten by switch. Commit or discard them first."
                ));
            }
        }
    }

    for path in target_files.keys() {
        let is_tracked = index_map.contains_key(path.as_str());
        if !is_tracked && Path::new(path).exists() {
            return Err(format!(
                "Untracked working tree file '{path}' would be overwritten by switch. Move or remove it first."
            ));
        }
    }

    // 3. Remove files present in current commit but gone in target commit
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

    // 4. Write new/changed files from target commit
    for (path, &(mode, sha1)) in &target_files {
        let disk_path = Path::new(path);
        let unchanged = current_files.get(path) == Some(&(mode, sha1)) && disk_path.exists();
        if unchanged {
            continue;
        }

        let (obj_type, content) = read_object(&repo.objects_dir, &hex::encode(sha1))?;
        if obj_type != ObjectType::Blob {
            return Err(format!("Expected blob object for '{path}'"));
        }

        if let Some(parent) = disk_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
            }
        }

        fs::write(disk_path, &content)
            .map_err(|e| format!("Failed to write '{path}': {e}"))?;

        let perm = if mode == 0o100755 { 0o755 } else { 0o644 };
        fs::set_permissions(disk_path, fs::Permissions::from_mode(perm))
            .map_err(|e| format!("Failed to set permissions on '{path}': {e}"))?;
    }

    // 5. Rebuild .pit/index to match target_files
    let mut new_index = Index::default();
    for (path, &(_, sha1)) in &target_files {
        let entry = IndexEntry::from_file(Path::new(path), sha1)?;
        new_index.upsert(entry);
    }
    new_index.save(&repo.index_file)?;

    Ok(())
}

pub fn run(target: &str, create: bool, detach: bool) -> Result<(), String> {
    let repo = RepoPaths::open();
    let (head_ref, head_commit) = resolve_head(&repo.pit_dir)?;

    // pit switch -c <new_branch>
    if create {
        let Some(commit_hex) = head_commit else {
            return Err("Cannot create a branch before the first commit".to_string());
        };
        create_branch(target, &commit_hex)?;
        fs::write(&repo.head_file, format!("ref: refs/heads/{target}\n"))
            .map_err(|e| format!("Failed to update .pit/HEAD: {e}"))?;
        println!("Switched to a new branch: '{target}'");
        return Ok(());
    }

    // pit switch --detach <commit_hash>
    if detach {
        let (obj_type, _) = read_object(&repo.objects_dir, target)?;
        if obj_type != ObjectType::Commit {
            return Err(format!("Target '{target}' is not a commit"));
        }
        checkout_commit(&repo, head_commit.as_deref(), target)?;
        fs::write(&repo.head_file, format!("{target}\n"))
            .map_err(|e| format!("Failed to update .pit/HEAD: {e}"))?;
        println!("HEAD is not at {}", &target[..7]);
        return Ok(());
    }

    // pit switch <branch>
    if head_ref.as_deref() == Some(&format!("refs/heads/{target}")) {
        println!("Already on '{target}'");
        return Ok(());
    }

    let target_commit = read_branch(&repo.pit_dir, target)?;
    checkout_commit(&repo, head_commit.as_deref(), &target_commit)?;
    fs::write(&repo.head_file, format!("ref: refs/heads/{target}\n"))
        .map_err(|e| format!("Failed to update .pit/HEAD: {e}"))?;
    println!("Switched to branch '{target}'");
    
    Ok(())
}
use std::collections::BTreeMap;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::RepoPaths;
use crate::core::index::Index;
use crate::core::objects::{write_object, ObjectType};
use crate::core::refs::resolve_head;
use crate::core::config::{read_author};
use crate::core::tree::{
    read_commit_tree,
    insert_path,
    write_tree,
};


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

    // Build nested tree map from stages entries
    let mut root = BTreeMap::new();
    for entry in &index.entries {
        if entry.stage() != 0 {
            return Err(format!("Unmerged entry in index: '{}'", entry.path))
        }
        let parts: Vec<&str> = entry.path.split('/').collect();
        insert_path(&mut root, &parts, entry.mode, entry.sha1)?;
    }

    // Write tree objects bottom-up
    let root_tree_sha1 = write_tree(&repo.objects_dir, &root)?;
    let root_tree_hex = hex::encode(root_tree_sha1);

    // Resolve HEAD and optional parent commit
    let (head_ref, parent_hash) = resolve_head(&repo.pit_dir)?;

    // Prevent empty commits (same tree as parent commit)
    if let Some(parent) = &parent_hash {
        let parent_tree = read_commit_tree(&repo.objects_dir, parent)?;
        if parent_tree == root_tree_hex {
            return Err("nothing to commit, working tree clean".to_string());
        }
    }

    // Gather auther + UNIX timestamp
    let (name, email) = read_author(&repo.pit_dir)?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("System clock error: {e}"))?
        .as_secs();
    let tz = "+0000";

    // Build and write commit object
    let mut body = format!("tree {root_tree_hex}\n");
    if let Some(parent) = parent_hash {
        body.push_str(&format!("parent {parent}\n"));
    }
    body.push_str(&format!("author {name} <{email}> {timestamp} {tz}\n"));
    body.push_str(&format!("committer {name} <{email}> {timestamp} {tz}\n"));
    body.push('\n');
    body.push_str(message);
    if !message.ends_with('\n') {
        body.push('\n');
    }

    let commit_sha1 = write_object(&repo.objects_dir, ObjectType::Commit, body.as_bytes())?;
    let commit_hex = hex::encode(commit_sha1);

    // Advance the branch ref (or detached HEAD)
    match head_ref {
        Some(ref_rel) => {
            let ref_path = &repo.pit_dir.join(&ref_rel);
            if let Some(parent_dir) = ref_path.parent() {
                fs::create_dir_all(parent_dir)
                    .map_err(|e| format!("Failed to create ref dir: {e}"))?;
            }
            fs::write(&ref_path, format!("{commit_hex}\n"))
                .map_err(|e| format!("Failed to update ref '{ref_rel}': {e}"))?;
            println!("[{ref_rel} {short}] {message}", short = &commit_hex[..7]);
        }
        None => {
            fs::write(&repo.pit_dir.join("HEAD"), format!("{commit_hex}\n"))
                .map_err(|e| format!("Failed to update .pit/HEAD: {e}"))?;
            println!("[detached HEAD {short}] {message}", short = &commit_hex[..7]);
        }
    }

    Ok(())
}
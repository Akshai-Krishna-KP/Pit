use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::RepoPaths;
use crate::core::index::Index;
use crate::core::objects::{write_object, ObjectType};
use crate::core::refs::resolve_head;
use crate::core::config::{read_author};
use crate::core::tree::read_commit_tree;

enum TreeNode {
    Blob {mode: u32, sha1: [u8; 20]},
    Dir(BTreeMap<String, TreeNode>),
}

/// Inserts a staged file path (e.g. `src/commands/add.rs`) into the nested tree map.
fn insert_path(
    dir: &mut BTreeMap<String, TreeNode>,
    parts: &[&str],
    mode: u32,
    sha1: [u8; 20],
) -> Result<(), String> {
    let Some((first, rest)) = parts.split_first() else {
        return Ok(());
    };

    if rest.is_empty() {
        dir.insert(first.to_string(), TreeNode::Blob { mode, sha1 });
        return Ok(());
    }

    let entry = dir
        .entry(first.to_string())
        .or_insert_with(|| TreeNode::Dir(BTreeMap::new()));

    match entry {
        TreeNode::Dir(children) => insert_path(children, rest, mode, sha1),
        TreeNode::Blob { .. } => Err(format!("Path conflict at '{first}' (file vs directory)")),
    }
}



/// Recursively writes tree objects bottom-up and returns the 20-byte hash of this tree.
fn write_tree(
    objects_dir: &Path,
    nodes: &BTreeMap<String, TreeNode>,
) -> Result<[u8; 20], String> {
    // Git sorts tree entries as if directory names had a trailing '/'
    // This is strictly for compatibility with Git
    let mut sorted: Vec<(&String, &TreeNode)> = nodes.iter().collect();
    sorted.sort_by(|(name_a, node_a), (name_b, node_b)| {
        let key_a = match node_a {
            TreeNode::Dir(_) => format!("{name_a}/"),
            TreeNode::Blob { .. } => (*name_a).clone(),
        };
        let key_b = match node_b {
            TreeNode::Dir(_) => format!("{name_b}/"),
            TreeNode::Blob { .. } => (*name_b).clone(),
        };
        key_a.as_bytes().cmp(key_b.as_bytes())
    });

    let mut body = Vec::new();

    for (name, node) in sorted {
        match node {
            // File
            TreeNode::Blob { mode, sha1 } => {
                // Format mode in octal with NO leading zero (e.g. "100644", "100755")
                body.extend_from_slice(format!("{mode:o} {name}\0").as_bytes());
                body.extend_from_slice(sha1);
            }
            // Subfolder
            TreeNode::Dir(children) => {
                // Call recursively to get to the child's hash
                let child_sha1 = write_tree(objects_dir, children)?;
                // Git tree mode for directories is always "40000" (no leading zero)
                body.extend_from_slice(format!("40000 {name}\0").as_bytes());
                body.extend_from_slice(&child_sha1);
            }
        }
    }

    write_object(objects_dir, ObjectType::Tree, &body)
}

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
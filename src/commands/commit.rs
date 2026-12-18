use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::index::Index;
use crate::core::objects::{write_object, ObjectType};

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

/// Reads `.pit/HEAD`, returning `(optional_ref_path, optional_parent_commit_hex)`.
fn resolve_head(pit_dir: &Path) -> Result<(Option<String>, Option<String>), String> {
    let head_path = pit_dir.join("HEAD");
    let head = fs::read_to_string(&head_path)
        .map_err(|e| format!("Failed to read .pit/HEAD: {e}"))?;
    let head = head.trim();

    if let Some(ref_rel) = head.strip_prefix("ref: ") {
        let ref_path = pit_dir.join(ref_rel);
        let parent = if ref_path.exists() {
            let hash = fs::read_to_string(&ref_path)
                .map_err(|e| format!("Failed to read ref '{ref_rel}': {e}"))?;
            let hash = hash.trim().to_string();
            if hash.is_empty() { None } else { Some(hash) }
        } else {
            None
        };
        Ok((Some(ref_rel.to_string()), parent))
    } else if head.len() == 40 {
        // Detached HEAD pointing straight at a commit hash
        Ok((None, Some(head.to_string())))
    } else {
        Err(format!("Invalid .pit/HEAD content: '{head}'"))
    }
}

/// Resolves `user.name` and `user.email` with Git's exact precedence:
/// 1. Environment variable (`GIT_AUTHOR_NAME` / `GIT_AUTHOR_EMAIL`)
/// 2. Local config (`.pit/config`)
/// 3. Global config (`~/.gitconfig`)
fn read_author(pit_dir: &Path) -> Result<(String, String), String> {
    let local = pit_dir.join("config");
    let global = std::env::var("HOME")
        .ok()
        .map(|home| Path::new(&home).join(".pitconfig"));

    let lookup = |env_key: &str, cfg_key: &str| {
        std::env::var(env_key)
            .ok()
            .filter(|v| !v.is_empty())
            .or_else(|| read_config_value(&local, "user", cfg_key))
            .or_else(|| {
                global
                    .as_deref()
                    .and_then(|p| read_config_value(p, "user", cfg_key))
            })
    };

    let name = lookup("PIT_AUTHOR_NAME", "name")
        .ok_or("Missing author name (set PIT_AUTHOR_NAME or user.name in config)")?;
    let email = lookup("PIT_AUTHOR_EMAIL", "email")
        .ok_or("Missing author email (set PIT_AUTHOR_EMAIL or user.email in config)")?;

    Ok((name, email))
}

/// Reads a key from an INI-style Git config file, e.g. section = "user", key = "name".
fn read_config_value(path: &Path, section: &str, key: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let target_header = format!("[{section}]");
    let mut in_section = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_section = trimmed == target_header;
            continue;
        }
        if in_section {
            if let Some((k, v)) = trimmed.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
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
    let pit_dir = Path::new(".pit");
    let objects_dir = pit_dir.join("objects");
    let index_path = pit_dir.join("index");

    // Load staging are
    let index = Index::load(&index_path)?;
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
    let root_tree_sha1 = write_tree(&objects_dir, &root)?;
    let root_tree_hex = hex::encode(root_tree_sha1);

    // Resolve HEAD and optional parent commit
    let (head_ref, parent_hash) = resolve_head(pit_dir)?;

    // Gather auther + UNIX timestamp
    let (name, email) = read_author(pit_dir)?;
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

    let commit_sha1 = write_object(&objects_dir, ObjectType::Commit, body.as_bytes())?;
    let commit_hex = hex::encode(commit_sha1);

    // Advance the branch ref (or detached HEAD)
    match head_ref {
        Some(ref_rel) => {
            let ref_path = pit_dir.join(&ref_rel);
            if let Some(parent_dir) = ref_path.parent() {
                fs::create_dir_all(parent_dir)
                    .map_err(|e| format!("Failed to create ref dir: {e}"))?;
            }
            fs::write(&ref_path, format!("{commit_hex}\n"))
                .map_err(|e| format!("Failed to update ref '{ref_rel}': {e}"))?;
            println!("[{ref_rel} {short}] {message}", short = &commit_hex[..7]);
        }
        None => {
            fs::write(pit_dir.join("HEAD"), format!("{commit_hex}\n"))
                .map_err(|e| format!("Failed to update .pit/HEAD: {e}"))?;
            println!("[detached HEAD {short}] {message}", short = &commit_hex[..7]);
        }
    }

    Ok(())
}
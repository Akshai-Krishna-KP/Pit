use std::path::Path;
use std::collections::BTreeMap;

use crate::core::objects::{read_object, write_object, ObjectType};

pub enum TreeNode {
    Blob {mode: u32, sha1: [u8; 20]},
    Dir(BTreeMap<String, TreeNode>),
}

/// Extracts the root tree 40-char hex hash from a commit object.
pub fn read_commit_tree(objects_dir: &Path, commit_hex: &str) -> Result<String, String> {
    let (obj_type, body) = read_object(objects_dir, commit_hex)?;
    if obj_type != ObjectType::Commit {
        return Err(format!("Expected commit object for '{commit_hex}'"));
    }

    let text = String::from_utf8(body)
        .map_err(|_| format!("Commit '{commit_hex}' contains invalid UTF-8"))?;

    for line in text.lines() {
        if let Some(tree_hex) = line.strip_prefix("tree ") {
            return Ok(tree_hex.trim().to_string());
        }
        if line.is_empty() {
            break;
        }
    }

    Err(format!("Commit '{commit_hex}' is missing a tree header"))
}

/// Recursively flattens a Git tree object into `path -> (mode, sha1)`.
pub fn flatten_tree(
    objects_dir: &Path,
    tree_hex: &str,
    prefix: &str,
    out: &mut BTreeMap<String, (u32, [u8; 20])>,
) -> Result<(), String> {
    let (obj_type, data) = read_object(objects_dir, tree_hex)?;
    if obj_type != ObjectType::Tree {
        return Err(format!("Expected tree object for '{tree_hex}'"));
    }

    let mut pos = 0;
    while pos < data.len() {
        // Parse "<mode> <name>\0<20-byte-sha1>"
        let space_pos = data[pos..]
            .iter()
            .position(|&b| b == b' ')
            .ok_or("Corrupted tree: missing space after mode")?
            + pos;
        let mode_str = std::str::from_utf8(&data[pos..space_pos])
            .map_err(|_| "Corrupted tree: invalid mode UTF-8")?;

        let null_pos = data[space_pos + 1..]
            .iter()
            .position(|&b| b == 0)
            .ok_or("Corrupted tree: missing null byte after filename")?
            + space_pos
            + 1;
        let name = std::str::from_utf8(&data[space_pos + 1..null_pos])
            .map_err(|_| "Corrupted tree: invalid filename UTF-8")?;

        let sha_start = null_pos + 1;
        let sha_end = sha_start + 20;
        if sha_end > data.len() {
            return Err("Corrupted tree: truncated SHA-1 hash".to_string());
        }
        let sha1: [u8; 20] = data[sha_start..sha_end].try_into().unwrap();
        pos = sha_end;

        let full_path = if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}/{name}")
        };

        if mode_str == "40000" {
            flatten_tree(objects_dir, &hex::encode(sha1), &full_path, out)?;
        } else {
            let mode = u32::from_str_radix(mode_str, 8)
                .map_err(|_| format!("Corrupted tree: invalid octal mode '{mode_str}'"))?;
            out.insert(full_path, (mode, sha1));
        }
    }

    Ok(())
}


/// Inserts a staged file path (e.g. `src/commands/add.rs`) into the nested tree map.
pub fn insert_path(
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
pub fn write_tree(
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

/// Builds and writes all tree objects from a flat `path -> (mode, sha1)` map.
pub fn write_tree_from_map(
    objects_dir: &Path,
    map: &BTreeMap<String, (u32, [u8; 20])>,
) -> Result<[u8; 20], String> {
    let mut root = BTreeMap::new();
    for (path, &(mode, sha1)) in map {
        let parts: Vec<&str> = path.split('/').collect();
        insert_path(&mut root, &parts, mode, sha1)?;
    }
    write_tree(objects_dir, &root)
}

/// Reads a commit's flattened tree into `path -> (mode, sha1)` (empty map if `None`).
pub fn load_tree_map(
    objects_dir: &Path,
    commit_hex: Option<&str>,
) -> Result<BTreeMap<String, (u32, [u8; 20])>, String> {
    let mut map = BTreeMap::new();
    if let Some(hex) = commit_hex {
        let tree_hex = read_commit_tree(objects_dir, hex)?;
        flatten_tree(objects_dir, &tree_hex, "", &mut map)?;
    }
    Ok(map)
}
use std::path::Path;
use std::collections::BTreeMap;

use crate::core::objects::{read_object, ObjectType};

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
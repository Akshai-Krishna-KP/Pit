//! Translate between stored directory snapshots and path-to-file maps used by commands.

use std::collections::BTreeMap;
use std::path::Path;

use crate::core::commit::read_commit;
use crate::core::objects::{ObjectType, read_object, write_object};

/// The file mode and blob ID stored at one path.
pub type TreeEntry = (u32, [u8; 20]);
/// A sorted snapshot view: each complete path points to its file mode and blob ID.
pub type TreeMap = BTreeMap<String, TreeEntry>;

/// A temporary directory structure used while building trees; files hold IDs, directories hold children.
pub enum TreeNode {
    Blob { mode: u32, sha1: [u8; 20] },
    Dir(BTreeMap<String, TreeNode>),
}

/// Read a stored directory tree into a flat map of file paths, modes, and blob IDs.
/// Decode one entry at a time. For directories, follow their tree ID recursively
/// and carry the parent path along so nested names stay complete.
pub fn flatten_tree(
    objects_dir: &Path,
    tree_hex: &str,
    prefix: &str,
    out: &mut TreeMap,
) -> Result<(), String> {
    let (obj_type, data) = read_object(objects_dir, tree_hex)?;
    if obj_type != ObjectType::Tree {
        return Err(format!("Expected tree object for '{tree_hex}'"));
    }

    let mut pos = 0;
    // Each entry is an octal mode, a name, a zero byte, then a raw 20-byte object ID.
    while pos < data.len() {
        let space_pos = data[pos..]
            .iter()
            .position(|&b| b == b' ')
            .ok_or("Corrupted tree: missing space after mode")?
            + pos;
        let mode_str = std::str::from_utf8(&data[pos..space_pos])
            .map_err(|_| "Corrupted tree: invalid mode UTF-8")?;

        // The name ends at a zero byte rather than at whitespace, since filenames may contain spaces.
        let null_pos = data[space_pos + 1..]
            .iter()
            .position(|&b| b == 0)
            .ok_or("Corrupted tree: missing null byte after filename")?
            + space_pos
            + 1;
        let name = std::str::from_utf8(&data[space_pos + 1..null_pos])
            .map_err(|_| "Corrupted tree: invalid filename UTF-8")?;

        // The next 20 bytes belong to the object ID; advance past them before parsing another entry.
        let sha_start = null_pos + 1;
        let sha_end = sha_start + 20;
        if sha_end > data.len() {
            return Err("Corrupted tree: truncated SHA-1 hash".to_string());
        }
        let sha1: [u8; 20] = data[sha_start..sha_end].try_into().unwrap();
        pos = sha_end;

        // Carry the directory prefix so src/main.rs does not become just main.rs.
        let full_path = if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}/{name}")
        };

        // Directory entries point to another tree; file entries become items in the output map.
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

/// Put a file into a nested in-memory directory tree.
/// Walk the path one component at a time, creating parent directory nodes as needed.
/// A file encountered where a parent directory is required is a path conflict.
pub fn insert_path(
    dir: &mut BTreeMap<String, TreeNode>,
    parts: &[&str],
    mode: u32,
    sha1: [u8; 20],
) -> Result<(), String> {
    let Some((first, rest)) = parts.split_first() else {
        return Ok(());
    };

    // The last component is the filename; earlier components must be directories.
    if rest.is_empty() {
        dir.insert(first.to_string(), TreeNode::Blob { mode, sha1 });
        return Ok(());
    }

    // Reuse a directory built for another file, or create it when this is its first child.
    let entry = dir
        .entry(first.to_string())
        .or_insert_with(|| TreeNode::Dir(BTreeMap::new()));

    match entry {
        TreeNode::Dir(children) => insert_path(children, rest, mode, sha1),
        TreeNode::Blob { .. } => Err(format!("Path conflict at '{first}' (file vs directory)")),
    }
}

/// Store a nested directory snapshot from the leaves upward.
/// Use Git's entry ordering and octal file modes so the serialized tree has the
/// expected layout. Write each child tree before storing the parent that names it.
pub fn write_tree(
    objects_dir: &Path,
    nodes: &BTreeMap<String, TreeNode>,
) -> Result<[u8; 20], String> {
    // Git compares directory names as though they end in /; a plain map order is not enough.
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

    // The body stores names and raw IDs. Directory IDs are only available after recursion.
    for (name, node) in sorted {
        match node {
            TreeNode::Blob { mode, sha1 } => {
                body.extend_from_slice(format!("{mode:o} {name}\0").as_bytes());
                body.extend_from_slice(sha1);
            }

            TreeNode::Dir(children) => {
                // Store the child first, then point the parent entry at the child's completed tree.
                let child_sha1 = write_tree(objects_dir, children)?;

                body.extend_from_slice(format!("40000 {name}\0").as_bytes());
                body.extend_from_slice(&child_sha1);
            }
        }
    }

    write_object(objects_dir, ObjectType::Tree, &body)
}

/// Build a nested directory tree from flat file paths, then store it and return its root ID.
pub fn write_tree_from_map(objects_dir: &Path, map: &TreeMap) -> Result<[u8; 20], String> {
    let mut root = BTreeMap::new();
    // Split each flat path into components before building its parent directories.
    for (path, &(mode, sha1)) in map {
        let parts: Vec<&str> = path.split('/').collect();
        insert_path(&mut root, &parts, mode, sha1)?;
    }
    write_tree(objects_dir, &root)
}

/// Load the file snapshot named by a commit, or return an empty map when there is no commit.
pub fn load_tree_map(objects_dir: &Path, commit_hex: Option<&str>) -> Result<TreeMap, String> {
    let mut map = BTreeMap::new();
    if let Some(hex) = commit_hex {
        let tree_hex = read_commit(objects_dir, hex)?.tree;
        flatten_tree(objects_dir, &tree_hex, "", &mut map)?;
    }
    Ok(map)
}

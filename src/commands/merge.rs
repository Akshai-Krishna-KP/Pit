use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::RepoPaths;
use crate::core::checkout::checkout_commit;
use crate::core::config::read_author;
use crate::core::index::{Index, IndexEntry};
use crate::core::objects::{read_object, write_object, ObjectType};
use crate::core::refs::{read_branch, resolve_head};
use crate::core::tree::{flatten_tree, insert_path, read_commit_tree, write_tree};

/// Returns all parent commit hashes listed in a commit object.
fn read_parents(objects_dir: &Path, commit_hex: &str) -> Result<Vec<String>, String> {
    let (obj_type, body) = read_object(objects_dir, commit_hex)?;
    if obj_type != ObjectType::Commit {
        return Err(format!("Expected commit object for '{commit_hex}'"));
    }

    let text = String::from_utf8(body)
        .map_err(|_| format!("Commit '{commit_hex}' contains invalid UTF-8"))?;

    let mut parents = Vec::new();
    for line in text.lines() {
        if line.is_empty() {
            break;
        }
        if let Some(p) = line.strip_prefix("parent ") {
            parents.push(p.trim().to_string());
        }
    }
    Ok(parents)
}

/// Collects `start` and all commits reachable from it via BFS across all parents.
fn all_ancestors(objects_dir: &Path, start: &str) -> Result<HashSet<String>, String> {
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    queue.push_back(start.to_string());

    while let Some(hash) = queue.pop_front() {
        if !visited.insert(hash.clone()) {
            continue;
        }
        for parent in read_parents(objects_dir, &hash)? {
            if !visited.contains(&parent) {
                queue.push_back(parent);
            }
        }
    }

    Ok(visited)
}

/// Finds the nearest common ancestor (merge base) of `ours` and `theirs`.
fn find_merge_base(
    objects_dir: &Path,
    ours_ancestors: &HashSet<String>,
    theirs: &str,
) -> Result<Option<String>, String> {
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    queue.push_back(theirs.to_string());

    while let Some(hash) = queue.pop_front() {
        if !visited.insert(hash.clone()) {
            continue;
        }
        if ours_ancestors.contains(&hash) {
            return Ok(Some(hash));
        }
        for parent in read_parents(objects_dir, &hash)? {
            if !visited.contains(&parent) {
                queue.push_back(parent);
            }
        }
    }

    Ok(None)
}

/// Reads a commit's flattened tree into `path -> (mode, sha1)`.
fn load_tree_map(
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

/// Writes a blob object to disk and restores its executable permission.
fn write_blob(objects_dir: &Path, path: &Path, mode: u32, sha1: [u8; 20]) -> Result<(), String> {
    let (obj_type, content) = read_object(objects_dir, &hex::encode(sha1))?;
    if obj_type != ObjectType::Blob {
        return Err(format!("Expected blob object for '{}'", path.display()));
    }
    write_bytes(path, &content, mode)
}

fn write_bytes(path: &Path, content: &[u8], mode: u32) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
        }
    }
    fs::write(path, content)
        .map_err(|e| format!("Failed to write '{}': {e}", path.display()))?;
    let perm = if mode == 0o100755 { 0o755 } else { 0o644 };
    fs::set_permissions(path, fs::Permissions::from_mode(perm))
        .map_err(|e| format!("Failed to set permissions on '{}': {e}", path.display()))?;
    Ok(())
}

/// Creates a conflict index entry with the given merge stage (1 = base, 2 = ours, 3 = theirs).
fn stage_entry(path: &str, mode: u32, sha1: [u8; 20], stage: u16) -> IndexEntry {
    let flags = ((stage & 0b11) << 12) | (path.len().min(0x0FFF) as u16);
    IndexEntry {
        ctime_sec: 0,
        ctime_nsec: 0,
        mtime_sec: 0,
        mtime_nsec: 0,
        dev: 0,
        ino: 0,
        mode,
        uid: 0,
        gid: 0,
        file_size: 0,
        sha1,
        flags,
        path: path.to_string(),
    }
}

/// Updates the current branch ref (or detached `HEAD`) to point at `commit_hex`.
fn update_head_ref(repo: &RepoPaths, head_ref: Option<&str>, commit_hex: &str) -> Result<(), String> {
    match head_ref {
        Some(ref_rel) => {
            let ref_path = repo.pit_dir.join(ref_rel);
            if let Some(parent_dir) = ref_path.parent() {
                fs::create_dir_all(parent_dir)
                    .map_err(|e| format!("Failed to create ref dir: {e}"))?;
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

pub fn run(branch_name: &str) -> Result<(), String> {
    let repo = RepoPaths::open();
    let (head_ref, head_commit) = resolve_head(&repo.pit_dir)?;
    let Some(ours) = head_commit else {
        return Err("Cannot merge before the first commit".to_string());
    };
    let theirs = read_branch(&repo.pit_dir, branch_name)?;

    // Case 1: Already up to date
    if ours == theirs {
        println!("Already up to date.");
        return Ok(());
    }

    let ours_ancestors = all_ancestors(&repo.objects_dir, &ours)?;
    if ours_ancestors.contains(&theirs) {
        println!("Already up to date.");
        return Ok(());
    }

    // Case 2: Fast-forward (`ours` is an ancestor of `theirs`)
    let theirs_ancestors = all_ancestors(&repo.objects_dir, &theirs)?;
    if theirs_ancestors.contains(&ours) {
        checkout_commit(&repo, Some(&ours), &theirs)?;
        update_head_ref(&repo, head_ref.as_deref(), &theirs)?;
        println!("Fast-forward {}..{}", &ours[..7], &theirs[..7]);
        return Ok(());
    }

    // Case 3: True 3-way merge
    let base = find_merge_base(&repo.objects_dir, &ours_ancestors, &theirs)?;
    let base_map = load_tree_map(&repo.objects_dir, base.as_deref())?;
    let ours_map = load_tree_map(&repo.objects_dir, Some(&ours))?;
    let theirs_map = load_tree_map(&repo.objects_dir, Some(&theirs))?;

    let all_paths: BTreeSet<&String> = base_map
        .keys()
        .chain(ours_map.keys())
        .chain(theirs_map.keys())
        .collect();

    let mut merged: BTreeMap<String, (u32, [u8; 20])> = BTreeMap::new();
    let mut conflict_entries: Vec<IndexEntry> = Vec::new();
    let mut conflicts: Vec<String> = Vec::new();

    for path in all_paths {
        let b = base_map.get(path).copied();
        let o = ours_map.get(path).copied();
        let t = theirs_map.get(path).copied();

        if o == t {
            // Both sides agree (or both deleted)
            if let Some(val) = o {
                merged.insert(path.clone(), val);
            }
        } else if b == o {
            // Only `theirs` changed/added/deleted
            if let Some(val) = t {
                merged.insert(path.clone(), val);
            }
        } else if b == t {
            // Only `ours` changed/added/deleted
            if let Some(val) = o {
                merged.insert(path.clone(), val);
            }
        } else {
            // Conflict: both sides modified or deleted differently
            conflicts.push(path.clone());
            if let Some((mode, sha1)) = b {
                conflict_entries.push(stage_entry(path, mode, sha1, 1));
            }
            if let Some((mode, sha1)) = o {
                conflict_entries.push(stage_entry(path, mode, sha1, 2));
            }
            if let Some((mode, sha1)) = t {
                conflict_entries.push(stage_entry(path, mode, sha1, 3));
            }

            // Write Git-style conflict markers if both sides have content
            if let (Some((o_mode, o_sha1)), Some((_, t_sha1))) = (o, t) {
                let (_, o_bytes) = read_object(&repo.objects_dir, &hex::encode(o_sha1))?;
                let (_, t_bytes) = read_object(&repo.objects_dir, &hex::encode(t_sha1))?;
                let mut content = Vec::new();
                content.extend_from_slice(b"<<<<<<< HEAD\n");
                content.extend_from_slice(&o_bytes);
                if !o_bytes.ends_with(b"\n") {
                    content.push(b'\n');
                }
                content.extend_from_slice(b"=======\n");
                content.extend_from_slice(&t_bytes);
                if !t_bytes.ends_with(b"\n") {
                    content.push(b'\n');
                }
                content.extend_from_slice(format!(">>>>>>> {branch_name}\n").as_bytes());
                write_bytes(Path::new(path), &content, o_mode)?;
            }
        }
    }

    // Update working tree for clean merged paths
    for path in ours_map.keys() {
        if !merged.contains_key(path) && !conflicts.contains(path) {
            let p = Path::new(path);
            if p.exists() {
                fs::remove_file(p)
                    .map_err(|e| format!("Failed to remove '{path}': {e}"))?;
            }
        }
    }
    for (path, &(mode, sha1)) in &merged {
        if ours_map.get(path) != Some(&(mode, sha1)) {
            write_blob(&repo.objects_dir, Path::new(path), mode, sha1)?;
        }
    }

    // If conflicts occurred, record stages 1/2/3 in index and stop before committing
    if !conflicts.is_empty() {
        let mut index = Index::default();
        for (path, &(_, sha1)) in &merged {
            index.upsert(IndexEntry::from_file(Path::new(path), sha1)?);
        }
        for entry in conflict_entries {
            index.entries.push(entry);
        }
        index.save(&repo.index_file)?;

        for path in &conflicts {
            eprintln!("CONFLICT (content): Merge conflict in {path}");
        }
        return Err("Automatic merge failed; fix conflicts and commit the result.".to_string());
    }

    // Clean 3-way merge: write merged tree + merge commit with TWO parents
    let mut root = BTreeMap::new();
    for (path, &(mode, sha1)) in &merged {
        let parts: Vec<&str> = path.split('/').collect();
        insert_path(&mut root, &parts, mode, sha1)?;
    }
    let root_tree_hex = hex::encode(write_tree(&repo.objects_dir, &root)?);

    let (name, email) = read_author(&repo.pit_dir)?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("System clock error: {e}"))?
        .as_secs();
    let tz = "+0000";

    let message = format!("Merge branch '{branch_name}'\n");
    let body = format!(
        "tree {root_tree_hex}\nparent {ours}\nparent {theirs}\nauthor {name} <{email}> {timestamp} {tz}\ncommitter {name} <{email}> {timestamp} {tz}\n\n{message}"
    );
    let commit_hex = hex::encode(write_object(
        &repo.objects_dir,
        ObjectType::Commit,
        body.as_bytes(),
    )?);

    let mut new_index = Index::default();
    for (path, &(_, sha1)) in &merged {
        new_index.upsert(IndexEntry::from_file(Path::new(path), sha1)?);
    }
    new_index.save(&repo.index_file)?;

    update_head_ref(&repo, head_ref.as_deref(), &commit_hex)?;
    println!("Merge made commit {}", &commit_hex[..7]);

    Ok(())
}
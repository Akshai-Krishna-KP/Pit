use std::collections::{HashSet, VecDeque};
use std::path::Path;

use crate::core::objects::{read_object, ObjectType};

/// Returns all parent commit hashes listed in a commit object.
pub fn read_parents(objects_dir: &Path, commit_hex: &str) -> Result<Vec<String>, String> {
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
pub fn all_ancestors(objects_dir: &Path, start: &str) -> Result<HashSet<String>, String> {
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
pub fn find_merge_base(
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

/// Walks first-parent links from `tip` back to (excluding) `base`, returned oldest-first.
pub fn collect_commits_since(
    objects_dir: &Path,
    tip: &str,
    base: &str,
) -> Result<Vec<String>, String> {
    let mut commits = Vec::new();
    let mut current = tip.to_string();

    while current != base {
        commits.push(current.clone());
        let parents = read_parents(objects_dir, &current)?;
        match parents.into_iter().next() {
            Some(parent) => current = parent,
            None => break,
        }
    }

    commits.reverse();
    Ok(commits)
}
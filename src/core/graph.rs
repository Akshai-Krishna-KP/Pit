//! Walk parent links between commits. A commit may have several parents after a merge.

use std::collections::{HashSet, VecDeque};
use std::path::Path;

use crate::core::commit::read_commit;

/// Collect a commit and every older commit reachable through its parents.
/// The queue visits nearby commits first; the set prevents revisiting a commit
/// when two branches lead back to the same history.
pub fn all_ancestors(objects_dir: &Path, start: &str) -> Result<HashSet<String>, String> {
    // Remember visited commits so shared history is processed once.
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    queue.push_back(start.to_string());

    while let Some(hash) = queue.pop_front() {
        if !visited.insert(hash.clone()) {
            continue;
        }
        for parent in read_commit(objects_dir, &hash)?.parents {
            if !visited.contains(&parent) {
                queue.push_back(parent);
            }
        }
    }

    Ok(visited)
}

/// Walk backward from theirs and return the first commit also in ours_ancestors.
/// This is a simple breadth-first search, not a complete choice among all possible
/// best merge bases in a complicated history.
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
        // The same commit on both sides is a place where their histories meet.
        if ours_ancestors.contains(&hash) {
            return Ok(Some(hash));
        }
        for parent in read_commit(objects_dir, &hash)?.parents {
            if !visited.contains(&parent) {
                queue.push_back(parent);
            }
        }
    }

    Ok(None)
}

/// Follow first parents from tip until base or the root, then return oldest first.
/// Rebase uses this order so an older change is replayed before the changes built
/// on top of it. Other parents of merge commits are not followed here.
pub fn collect_commits_since(
    objects_dir: &Path,
    tip: &str,
    base: &str,
) -> Result<Vec<String>, String> {
    let mut commits = Vec::new();
    let mut current = tip.to_string();

    // Only the first parent continues this chain; reaching a root ends the walk.
    while current != base {
        commits.push(current.clone());
        let parents = read_commit(objects_dir, &current)?.parents;
        match parents.into_iter().next() {
            Some(parent) => current = parent,
            None => break,
        }
    }

    // The backward walk collected newest first, but replay needs the opposite order.
    commits.reverse();
    Ok(commits)
}

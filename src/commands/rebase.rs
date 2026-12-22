use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::RepoPaths;
use crate::core::checkout::checkout_commit;
use crate::core::config::read_author;
use crate::core::graph::{all_ancestors, collect_commits_since, find_merge_base};
use crate::core::objects::{read_object, write_object, ObjectType};
use crate::core::refs::{read_branch, resolve_head};
use crate::core::tree::{load_tree_map, write_tree_from_map};

struct ReplayMeta {
    first_parent: Option<String>,
    author_line: String,
    message: String,
}

/// Extracts the first parent, raw `author` header line, and message from a commit object.
fn read_commit_meta(objects_dir: &std::path::Path, commit_hex: &str) -> Result<ReplayMeta, String> {
    let (obj_type, body) = read_object(objects_dir, commit_hex)?;
    if obj_type != ObjectType::Commit {
        return Err(format!("Expected commit object for '{commit_hex}'"));
    }

    let text = String::from_utf8(body)
        .map_err(|_| format!("Commit '{commit_hex}' contains invalid UTF-8"))?;
    let (headers, message) = text.split_once("\n\n").unwrap_or((text.as_str(), ""));

    let mut first_parent = None;
    let mut author_line = String::new();
    for line in headers.lines() {
        if first_parent.is_none() {
            if let Some(p) = line.strip_prefix("parent ") {
                first_parent = Some(p.trim().to_string());
            }
        }
        if let Some(a) = line.strip_prefix("author ") {
            author_line = a.to_string();
        }
    }

    Ok(ReplayMeta {
        first_parent,
        author_line,
        message: message.to_string(),
    })
}

/// Updates the current branch ref (or detached `HEAD`) to `commit_hex`.
fn update_head_ref(
    repo: &RepoPaths,
    head_ref: Option<&str>,
    commit_hex: &str,
) -> Result<(), String> {
    match head_ref {
        Some(ref_rel) => {
            let ref_path = repo.pit_dir.join(ref_rel);
            if let Some(parent) = ref_path.parent() {
                fs::create_dir_all(parent)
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

/// Performs an in-memory 3-way tree merge. Returns conflicting paths if any occur.
fn merge_maps(
    base: &BTreeMap<String, (u32, [u8; 20])>,
    ours: &BTreeMap<String, (u32, [u8; 20])>,
    theirs: &BTreeMap<String, (u32, [u8; 20])>,
) -> Result<BTreeMap<String, (u32, [u8; 20])>, Vec<String>> {
    let all_paths: BTreeSet<&String> = base
        .keys()
        .chain(ours.keys())
        .chain(theirs.keys())
        .collect();

    let mut merged = BTreeMap::new();
    let mut conflicts = Vec::new();

    for path in all_paths {
        let b = base.get(path).copied();
        let o = ours.get(path).copied();
        let t = theirs.get(path).copied();

        if o == t {
            if let Some(val) = o {
                merged.insert(path.clone(), val);
            }
        } else if b == o {
            if let Some(val) = t {
                merged.insert(path.clone(), val);
            }
        } else if b == t {
            if let Some(val) = o {
                merged.insert(path.clone(), val);
            }
        } else {
            conflicts.push(path.clone());
        }
    }

    if conflicts.is_empty() {
        Ok(merged)
    } else {
        Err(conflicts)
    }
}

pub fn run(onto_branch: &str) -> Result<(), String> {
    let repo = RepoPaths::open();
    let (head_ref, head_commit) = resolve_head(&repo.pit_dir)?;
    let Some(ours) = head_commit else {
        return Err("Cannot rebase before the first commit".to_string());
    };
    let onto = read_branch(&repo.pit_dir, onto_branch)?;

    // Case 1: Already up to date
    if ours == onto {
        println!("Current branch is up to date.");
        return Ok(());
    }

    let ours_ancestors = all_ancestors(&repo.objects_dir, &ours)?;
    if ours_ancestors.contains(&onto) {
        println!("Current branch is up to date.");
        return Ok(());
    }

    // Case 2: Fast-forward (`ours` is an ancestor of `onto`)
    let onto_ancestors = all_ancestors(&repo.objects_dir, &onto)?;
    if onto_ancestors.contains(&ours) {
        checkout_commit(&repo, Some(&ours), &onto)?;
        update_head_ref(&repo, head_ref.as_deref(), &onto)?;
        println!("Fast-forwarded to {onto_branch}.");
        return Ok(());
    }

    // Case 3: Diverged branches — find merge base and replay commits oldest-first
    let Some(base) = find_merge_base(&repo.objects_dir, &ours_ancestors, &onto)? else {
        return Err("No common ancestor found between branches".to_string());
    };

    let to_replay = collect_commits_since(&repo.objects_dir, &ours, &base)?;
    let (committer_name, committer_email) = read_author(&repo.pit_dir)?;
    let mut current_parent = onto;

    for commit_hex in &to_replay {
        let meta = read_commit_meta(&repo.objects_dir, commit_hex)?;

        let base_map = load_tree_map(&repo.objects_dir, meta.first_parent.as_deref())?;
        let ours_map = load_tree_map(&repo.objects_dir, Some(&current_parent))?;
        let theirs_map = load_tree_map(&repo.objects_dir, Some(commit_hex))?;

        let merged = merge_maps(&base_map, &ours_map, &theirs_map).map_err(|conflicts| {
            format!(
                "Rebase stopped on conflict in commit {} ({})",
                &commit_hex[..7],
                conflicts.join(", ")
            )
        })?;

        let new_tree_hex = hex::encode(write_tree_from_map(&repo.objects_dir, &merged)?);
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| format!("System clock error: {e}"))?
            .as_secs();

        // Preserve original author line and commit message; link to `current_parent`
        let mut body = format!(
            "tree {new_tree_hex}\nparent {current_parent}\nauthor {}\ncommitter {committer_name} <{committer_email}> {timestamp} +0000\n\n{}",
            meta.author_line, meta.message
        );
        if !body.ends_with('\n') {
            body.push('\n');
        }

        current_parent = hex::encode(write_object(
            &repo.objects_dir,
            ObjectType::Commit,
            body.as_bytes(),
        )?);
    }

    // Apply the final rebased snapshot and move the branch ref
    checkout_commit(&repo, Some(&ours), &current_parent)?;
    update_head_ref(&repo, head_ref.as_deref(), &current_parent)?;
    println!(
        "Successfully rebased {} commit(s) onto '{onto_branch}'.",
        to_replay.len()
    );

    Ok(())
}

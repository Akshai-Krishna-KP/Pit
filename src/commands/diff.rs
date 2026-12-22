use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::IsTerminal;
use std::path::Path;

use crate::RepoPaths;
use crate::core::index::{Index, IndexEntry};
use crate::core::objects::{read_object, ObjectType};
use crate::core::refs::resolve_head;
use crate::core::tree::load_tree_map;

enum DiffLine<'a> {
    Context(&'a str),
    Remove(&'a str),
    Add(&'a str),
}

/// Computes a line-by-line diff between `old` and `new` using Longest Common Subsequence (LCS).
fn diff_lines<'a>(old: &'a [&'a str], new: &'a [&'a str]) -> Vec<DiffLine<'a>> {
    let m = old.len();
    let n = new.len();

    // Build LCS DP table bottom-up
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            dp[i][j] = if old[i] == new[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }

    // Backtrack to emit diff operations in order
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < m && j < n {
        if old[i] == new[j] {
            out.push(DiffLine::Context(old[i]));
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push(DiffLine::Remove(old[i]));
            i += 1;
        } else {
            out.push(DiffLine::Add(new[j]));
            j += 1;
        }
    }
    while i < m {
        out.push(DiffLine::Remove(old[i]));
        i += 1;
    }
    while j < n {
        out.push(DiffLine::Add(new[j]));
        j += 1;
    }

    out
}

fn read_blob_bytes(objects_dir: &Path, sha1: [u8; 20]) -> Result<Vec<u8>, String> {
    let (obj_type, content) = read_object(objects_dir, &hex::encode(sha1))?;
    if obj_type != ObjectType::Blob {
        return Err(format!("Expected blob object for {}", hex::encode(sha1)));
    }
    Ok(content)
}

fn print_file_diff(path: &str, old_bytes: &[u8], new_bytes: &[u8], use_color: bool) {
    if old_bytes == new_bytes {
        return;
    }

    let (bold, red, green, reset) = if use_color {
        ("\x1b[1m", "\x1b[31m", "\x1b[32m", "\x1b[0m")
    } else {
        ("", "", "", "")
    };

    println!("{bold}diff --git a/{path} b/{path}{reset}");
    println!("{bold}--- a/{path}{reset}");
    println!("{bold}+++ b/{path}{reset}");

    // Treat files containing a null byte as binary
    if old_bytes.contains(&0) || new_bytes.contains(&0) {
        println!("Binary files a/{path} and b/{path} differ");
        return;
    }

    let old_text = String::from_utf8_lossy(old_bytes);
    let new_text = String::from_utf8_lossy(new_bytes);
    let old_lines: Vec<&str> = old_text.lines().collect();
    let new_lines: Vec<&str> = new_text.lines().collect();

    for line in diff_lines(&old_lines, &new_lines) {
        match line {
            DiffLine::Context(s) => println!(" {s}"),
            DiffLine::Remove(s) => println!("{red}-{s}{reset}"),
            DiffLine::Add(s) => println!("{green}+{s}{reset}"),
        }
    }
}

pub fn run(staged: bool) -> Result<(), String> {
    let repo = RepoPaths::open();
    let use_color = std::io::stdout().is_terminal();

    let index = Index::load(&repo.index_file)?;
    let index_map: BTreeMap<&str, &IndexEntry> = index
        .entries
        .iter()
        .filter(|e| e.stage() == 0)
        .map(|e| (e.path.as_str(), e))
        .collect();

    if staged {
        // Mode 1: `pit diff --staged` (HEAD tree vs Index)
        let (_, head_commit) = resolve_head(&repo.pit_dir)?;
        let head_map = load_tree_map(&repo.objects_dir, head_commit.as_deref())?;

        let all_paths: BTreeSet<&str> = head_map
            .keys()
            .map(|s| s.as_str())
            .chain(index_map.keys().copied())
            .collect();

        for path in all_paths {
            let old_sha = head_map.get(path).map(|&(_, sha)| sha);
            let new_sha = index_map.get(path).map(|e| e.sha1);
            if old_sha == new_sha {
                continue;
            }

            let old_bytes = match old_sha {
                Some(sha) => read_blob_bytes(&repo.objects_dir, sha)?,
                None => Vec::new(),
            };
            let new_bytes = match new_sha {
                Some(sha) => read_blob_bytes(&repo.objects_dir, sha)?,
                None => Vec::new(),
            };

            print_file_diff(path, &old_bytes, &new_bytes, use_color);
        }
    } else {
        // Mode 2: `pit diff` (Index vs Working Tree)
        for (&path, entry) in &index_map {
            let disk_path = Path::new(path);
            if disk_path.exists() && entry.matches_disk(disk_path)? {
                continue;
            }

            let old_bytes = read_blob_bytes(&repo.objects_dir, entry.sha1)?;
            let new_bytes = if disk_path.exists() {
                fs::read(disk_path)
                    .map_err(|e| format!("Failed to read '{path}': {e}"))?
            } else {
                Vec::new()
            };

            print_file_diff(path, &old_bytes, &new_bytes, use_color);
        }
    }

    Ok(())
}

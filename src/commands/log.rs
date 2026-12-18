// Git log
// Start at HEAD and resolve the current commit and it;s parent
// Read and parse the commit object
// Print the commit
// Jump to the parent and repeat
use chrono::DateTime;

use crate::RepoPaths;
use crate::core::objects::{read_object, ObjectType};
use crate::core::refs::resolve_head;

struct CommitInfo {
    parents: Vec<String>,
    author: String,
    date: String,
    message: String,
}

fn format_git_date(ts: i64, tz: &str) -> String {
    DateTime::parse_from_str(&format!("{ts} {tz}"), "%s %z")
        .map(|dt| dt.format("%a %b %-d %H:%M:%S %Y %z").to_string())
        .unwrap_or_else(|_| format!("{ts} {tz}"))
}

/// Parses a raw Git commit object body into header and message
fn parse_commit(body: Vec<u8>, hash_hex: &str) -> Result<CommitInfo, String> {
    let text = String::from_utf8(body)
        .map_err(|_| format!("Commit '{hash_hex}' contains invalid UTF-8"))?;

    // Split headers from commit message at the first blank line
    let (headers, message) = text
        .split_once("\n\n")
        .unwrap_or((text.as_str(), ""));

    let mut parents = Vec::new();
    let mut author = String::new();
    let mut date = String::new();

    for line in headers.lines() {
        if let Some(parent) = line.strip_prefix("parent ") {
            parents.push(parent.trim().to_string());
        }
        else if let Some(raw_author) = line.strip_prefix("author ") {
            let parts: Vec<&str> = raw_author.rsplitn(3, ' ').collect();
            if parts.len() == 3 {
                let ts: i64 = parts[1].parse().unwrap_or(0);
                date = format_git_date(ts, parts[0]);
                author = parts[2].to_string();
            }
            else {
                author = raw_author.to_string();
            }
        }
    }

    Ok(CommitInfo {
        parents,
        author,
        date,
        message: message.trim_end().to_string(),
    })
}

pub fn run() -> Result<(), String> {
    let repo = RepoPaths::open();

    let (head_ref, head_commit) = resolve_head(&repo.pit_dir)?;
    let Some(mut current) = head_commit else {
        return  Err("No commits yet".to_string());
    };

    let head_decoration = match head_ref {
        Some(ref_rel) => {
            let branch = ref_rel.strip_prefix("refs/heads/").unwrap_or(&ref_rel);
            format!(" (HEAD -> {branch})")
        }
        None => " (HEAD)".to_string(),
    };

    let mut is_first = true;
    loop {
        let (obj_type, body) = read_object(&repo.objects_dir, &current)?;
        if obj_type != ObjectType::Commit {
            return Err(format!("Expected commit object for '{current}'"));
        }

        let commit: CommitInfo = parse_commit(body, &current)?;

        let decoration = if is_first {&head_decoration} else {""};
        println!("Commit  {current}{decoration}");
        println!("Author: {}", commit.author);
        println!("Date:   {}", commit.date);
        println!();
        for line in commit.message.lines() {
            println!("  {line}");
        }
        println!();

        is_first = false;

        // Follow the first parent
        match commit.parents.first() {
            Some(parent) => current = parent.clone(),
            None => break,
        }
    }

    Ok(())
}
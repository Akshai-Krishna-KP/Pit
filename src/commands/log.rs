// Git log
// Start at HEAD and resolve the current commit and it;s parent
// Read and parse the commit object
// Print the commit
// Jump to the parent and repeat
use chrono::DateTime;

use crate::RepoPaths;
use crate::core::commit::read_commit;
use crate::core::refs::resolve_head;

fn format_git_date(ts: i64, tz: &str) -> String {
    DateTime::parse_from_str(&format!("{ts} {tz}"), "%s %z")
        .map(|dt| dt.format("%a %b %-d %H:%M:%S %Y %z").to_string())
        .unwrap_or_else(|_| format!("{ts} {tz}"))
}

/// Splits the raw author header for display without changing stored commit data.
fn author_display(raw_author: &str) -> (String, String) {
    let parts: Vec<&str> = raw_author.rsplitn(3, ' ').collect();
    if parts.len() == 3 {
        let timestamp = parts[1].parse().unwrap_or(0);
        (parts[2].to_string(), format_git_date(timestamp, parts[0]))
    } else {
        (raw_author.to_string(), String::new())
    }
}

pub fn run() -> Result<(), String> {
    let repo = RepoPaths::open();

    let (head_ref, head_commit) = resolve_head(&repo.pit_dir)?;
    let Some(mut current) = head_commit else {
        return Err("No commits yet".to_string());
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
        let commit = read_commit(&repo.objects_dir, &current)?;
        let (author, date) = author_display(&commit.author);

        let decoration = if is_first { &head_decoration } else { "" };
        println!("Commit  {current}{decoration}");
        println!("Author: {author}");
        println!("Date:   {date}");
        println!();
        for line in commit.message.trim_end().lines() {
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

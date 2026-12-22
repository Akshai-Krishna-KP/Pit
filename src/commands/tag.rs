use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::RepoPaths;
use crate::core::config::read_author;
use crate::core::objects::{write_object, ObjectType};
use crate::core::refs::resolve_head;

fn collect_tags(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<(), String> {
    if !dir.is_dir() {
        return Ok(());
    }

    let entries = fs::read_dir(dir)
        .map_err(|e| format!("Failed to read tags dir '{}': {e}", dir.display()))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("Failed to read tag entry: {e}"))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let full = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };

        if path.is_dir() {
            collect_tags(&path, &full, out)?;
        } else if path.is_file() {
            out.push(full);
        }
    }

    Ok(())
}

pub fn run(
    name: Option<&str>,
    annotate: bool,
    message: Option<&str>,
    delete: bool,
) -> Result<(), String> {
    let repo = RepoPaths::open();
    let tags_dir = repo.refs_dir.join("tags");

    // Case 1: `pit tag -d <name>`
    if delete {
        let Some(tag_name) = name else {
            return Err("Tag name required for -d".to_string());
        };
        let tag_path = tags_dir.join(tag_name);
        if !tag_path.exists() {
            return Err(format!("Tag '{tag_name}' not found"));
        }
        fs::remove_file(&tag_path)
            .map_err(|e| format!("Failed to delete tag '{tag_name}': {e}"))?;
        println!("Deleted tag '{tag_name}'");
        return Ok(());
    }

    // Case 2: `pit tag` (list all tags)
    let Some(tag_name) = name else {
        let mut tags = Vec::new();
        collect_tags(&tags_dir, "", &mut tags)?;
        tags.sort();
        for tag in tags {
            println!("{tag}");
        }
        return Ok(());
    };

    // Case 3: Create tag (lightweight or annotated)
    let (_, head_commit) = resolve_head(&repo.pit_dir)?;
    let Some(commit_hex) = head_commit else {
        return Err("Cannot create a tag before the first commit".to_string());
    };

    let tag_path = tags_dir.join(tag_name);
    if tag_path.exists() {
        return Err(format!("Tag '{tag_name}' already exists"));
    }

    let target_hex = if annotate || message.is_some() {
        let Some(msg) = message else {
            return Err("Annotated tag requires -m <message>".to_string());
        };
        let (author_name, author_email) = read_author(&repo.pit_dir)?;
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| format!("System clock error: {e}"))?
            .as_secs();

        let mut body = format!(
            "object {commit_hex}\ntype commit\ntag {tag_name}\ntagger {author_name} <{author_email}> {timestamp} +0000\n\n{msg}"
        );
        if !msg.ends_with('\n') {
            body.push('\n');
        }

        hex::encode(write_object(
            &repo.objects_dir,
            ObjectType::Tag,
            body.as_bytes(),
        )?)
    } else {
        commit_hex
    };

    if let Some(parent) = tag_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create tags dir: {e}"))?;
    }
    fs::write(&tag_path, format!("{target_hex}\n"))
        .map_err(|e| format!("Failed to write tag '{tag_name}': {e}"))?;

    Ok(())
}

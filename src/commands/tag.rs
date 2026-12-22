use std::fs;

use crate::RepoPaths;
use crate::core::identity::current_identity;
use crate::core::objects::{ObjectType, write_message_object};
use crate::core::refs::{list_refs, resolve_head, write_ref};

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
        for tag in list_refs(&tags_dir)? {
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
        let identity = current_identity(&repo.pit_dir)?;
        let headers =
            format!("object {commit_hex}\ntype commit\ntag {tag_name}\ntagger {identity}\n");
        write_message_object(&repo.objects_dir, ObjectType::Tag, &headers, msg)?
    } else {
        commit_hex
    };

    write_ref(&repo.pit_dir, &format!("refs/tags/{tag_name}"), &target_hex)?;
    Ok(())
}

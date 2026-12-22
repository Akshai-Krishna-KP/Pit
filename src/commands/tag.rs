//! List, delete, or create names for saved commits.

use std::fs;

use crate::RepoPaths;
use crate::core::identity::current_identity;
use crate::core::objects::{ObjectType, write_message_object};
use crate::core::refs::{list_refs, resolve_head, write_ref};

/// Create a lightweight pointer or an annotated tag with a message and identity.
/// Both kinds live under refs/tags, but annotated tags point to a separate tag object.
pub fn run(
    name: Option<&str>,
    annotate: bool,
    message: Option<&str>,
    delete: bool,
) -> Result<(), String> {
    let repo = RepoPaths::open();
    let tags_dir = repo.refs_dir.join("tags");

    // Deleting a tag removes its name; it does not remove the saved commit or object.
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

    // With no name, list existing tags instead of creating one.
    let Some(tag_name) = name else {
        for tag in list_refs(&tags_dir)? {
            println!("{tag}");
        }
        return Ok(());
    };

    let (_, head_commit) = resolve_head(&repo.pit_dir)?;
    let Some(commit_hex) = head_commit else {
        return Err("Cannot create a tag before the first commit".to_string());
    };

    let tag_path = tags_dir.join(tag_name);
    if tag_path.exists() {
        return Err(format!("Tag '{tag_name}' already exists"));
    }

    // An annotation needs its own object. A lightweight tag points straight to the commit.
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

    // Save the tag name after its target object is ready.
    write_ref(&repo.pit_dir, &format!("refs/tags/{tag_name}"), &target_hex)?;
    Ok(())
}

use std::fs;

use crate::RepoPaths;
use crate::core::objects::{read_object, ObjectType};
use crate::core::refs::{create_branch, read_branch, resolve_head};
use crate::core::checkout::checkout_commit;

pub fn run(target: &str, create: bool, detach: bool) -> Result<(), String> {
    let repo = RepoPaths::open();
    let (head_ref, head_commit) = resolve_head(&repo.pit_dir)?;

    // pit switch -c <new_branch>
    if create {
        let Some(commit_hex) = head_commit else {
            return Err("Cannot create a branch before the first commit".to_string());
        };
        create_branch(target, &commit_hex)?;
        fs::write(&repo.head_file, format!("ref: refs/heads/{target}\n"))
            .map_err(|e| format!("Failed to update .pit/HEAD: {e}"))?;
        println!("Switched to a new branch: '{target}'");
        return Ok(());
    }

    // pit switch --detach <commit_hash>
    if detach {
        let (obj_type, _) = read_object(&repo.objects_dir, target)?;
        if obj_type != ObjectType::Commit {
            return Err(format!("Target '{target}' is not a commit"));
        }
        checkout_commit(&repo, head_commit.as_deref(), target)?;
        fs::write(&repo.head_file, format!("{target}\n"))
            .map_err(|e| format!("Failed to update .pit/HEAD: {e}"))?;
        println!("HEAD is not at {}", &target[..7]);
        return Ok(());
    }

    // pit switch <branch>
    if head_ref.as_deref() == Some(&format!("refs/heads/{target}")) {
        println!("Already on '{target}'");
        return Ok(());
    }

    let target_commit = read_branch(&repo.pit_dir, target)?;
    checkout_commit(&repo, head_commit.as_deref(), &target_commit)?;
    fs::write(&repo.head_file, format!("ref: refs/heads/{target}\n"))
        .map_err(|e| format!("Failed to update .pit/HEAD: {e}"))?;
    println!("Switched to branch '{target}'");
    
    Ok(())
}
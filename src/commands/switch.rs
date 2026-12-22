//! Select a branch or a detached commit and check out its snapshot.

use crate::RepoPaths;
use crate::core::checkout::checkout_commit;
use crate::core::commit::read_commit;
use crate::core::refs::{create_branch, read_branch, resolve_head, update_head_ref, write_ref};

/// Create a branch at HEAD, switch to an existing branch, or detach at a commit.
/// For a different snapshot, let the shared checkout helper check local changes
/// and update files before changing HEAD.
pub fn run(target: &str, create: bool, detach: bool) -> Result<(), String> {
    let repo = RepoPaths::open();
    let (head_ref, head_commit) = resolve_head(&repo.pit_dir)?;

    // A new branch starts at the current commit, so no working files need replacing.
    if create {
        let Some(commit_hex) = head_commit else {
            return Err("Cannot create a branch before the first commit".to_string());
        };
        create_branch(&repo.pit_dir, target, &commit_hex)?;
        write_ref(&repo.pit_dir, "HEAD", &format!("ref: refs/heads/{target}"))?;
        println!("Switched to a new branch: '{target}'");
        return Ok(());
    }

    // Detached HEAD stores a commit ID directly instead of following a branch name.
    if detach {
        read_commit(&repo.objects_dir, target)?;
        checkout_commit(&repo, head_commit.as_deref(), target)?;
        update_head_ref(&repo.pit_dir, None, target)?;
        println!("HEAD is not at {}", &target[..7]);
        return Ok(());
    }

    if head_ref.as_deref() == Some(&format!("refs/heads/{target}")) {
        println!("Already on '{target}'");
        return Ok(());
    }

    // Check out the destination first. Change the branch pointer in HEAD only if checkout succeeds.
    let target_commit = read_branch(&repo.pit_dir, target)?;
    checkout_commit(&repo, head_commit.as_deref(), &target_commit)?;
    write_ref(&repo.pit_dir, "HEAD", &format!("ref: refs/heads/{target}"))?;
    println!("Switched to branch '{target}'");

    Ok(())
}

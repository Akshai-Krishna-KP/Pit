//! List, create, or delete local branch pointers.

use std::io::IsTerminal;

use crate::RepoPaths;
use crate::core::refs::{create_branch, delete_branch, list_branches, resolve_head};

/// Handle branch listing, creation, and deletion.
/// Creating a branch copies the current commit ID; it does not copy working files.
pub fn run(name: Option<&str>, delete: bool) -> Result<(), String> {
    let repo = RepoPaths::open();

    // Deletion only removes the named branch pointer.
    if delete {
        let Some(branch_name) = name else {
            return Err("Branch name required for -d".to_string());
        };
        delete_branch(&repo.pit_dir, branch_name)?;
        println!("Deleted branch {branch_name}");
        return Ok(());
    }

    // A new branch needs an existing commit to point to.
    if let Some(branch_name) = name {
        let (_, head_commit) = resolve_head(&repo.pit_dir)?;
        let Some(commit_hex) = head_commit else {
            return Err("Commit create a branch before the firs commit".to_string());
        };
        create_branch(&repo.pit_dir, branch_name, &commit_hex)?;
        return Ok(());
    }

    // With no name, list branches and mark the one HEAD currently follows.
    let (head_ref, _) = resolve_head(&repo.pit_dir)?;
    let current = head_ref
        .as_deref()
        .and_then(|r| r.strip_prefix("refs/heads/"));
    let branches = list_branches(&repo.pit_dir)?;

    // Use color in a terminal, but keep redirected output plain.
    let (green, reset) = if std::io::stdout().is_terminal() {
        ("\x1b[32m", "\x1b[0m")
    } else {
        ("", "")
    };

    for branch in branches {
        if current == Some(branch.as_str()) {
            println!("* {green}{branch}{reset}");
        } else {
            println!("  {branch}");
        }
    }

    Ok(())
}

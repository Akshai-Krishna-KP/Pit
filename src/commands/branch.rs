// Branch are cheap pointers. It only writes the current HEAD
// commit hash to .pit/refs/heads/dev

use std::io::IsTerminal;

use crate::RepoPaths;
use crate::core::refs::{create_branch, delete_branch, list_branches, resolve_head};

pub fn run(name: Option<&str>, delete: bool) -> Result<(), String> {
    let repo = RepoPaths::open();

    // Case: branch -d <name>
    if delete {
        let Some(branch_name) = name else {
            return Err("Branch name required for -d".to_string());
        };
        delete_branch(&repo.pit_dir, branch_name)?;
        println!("Deleted branch {branch_name}");
        return Ok(());
    }

    // Case: branch <name>
    if let Some(branch_name) = name {
        let (_, head_commit) = resolve_head(&repo.pit_dir)?;
        let Some(commit_hex) = head_commit else {
            return Err("Commit create a branch before the firs commit".to_string());
        };
        create_branch(&repo.pit_dir, branch_name, &commit_hex)?;
        return Ok(());
    }

    // Case: `branch`
    let (head_ref, _) = resolve_head(&repo.pit_dir)?;
    let current = head_ref
        .as_deref()
        .and_then(|r| r.strip_prefix("refs/heads/"));
    let branches = list_branches(&repo.pit_dir)?;

    // Compleltely optional, Only for visual que in terminal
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

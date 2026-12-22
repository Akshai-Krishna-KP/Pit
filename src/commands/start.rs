//! Create the folders and starting HEAD pointer for a Pit repository.

use std::fs;
use std::path::Path;

/// Create an empty repository in .pit, or leave an existing one alone.
pub fn run() -> Result<(), String> {
    let root_dir = Path::new(".pit");
    if root_dir.exists() {
        println!("Pit repository already exist!");
        return Ok(());
    }

    // Objects hold saved contents and snapshots. Refs hold names pointing to commits.
    fs::create_dir_all(root_dir.join("objects"))
        .map_err(|e| format!("failed to create .pit/objects: {e}"))?;
    fs::create_dir_all(root_dir.join("refs").join("heads"))
        .map_err(|e| format!("failed to create .pit/refs/heads: {e}"))?;
    fs::create_dir_all(root_dir.join("refs").join("tags"))
        .map_err(|e| format!("failed to create .pit/refs/heads: {e}"))?;
    fs::create_dir_all(root_dir.join("refs").join("remotes"))
        .map_err(|e| format!("failed to create .pit/refs/heads: {e}"))?;
    // Choose main as the starting branch. Its branch file appears after the first commit.
    fs::write(root_dir.join("HEAD"), "ref: refs/heads/main\n")
        .map_err(|e| format!("failed to create .pit/HEAD: {e}"))?;

    println!("Initialized empty pit repository in .pit/");
    Ok(())
}

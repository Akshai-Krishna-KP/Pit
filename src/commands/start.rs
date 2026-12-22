use std::fs;
use std::path::Path;

pub fn run() -> Result<(), String> {
    // Get the Path to the folder.
    let root_dir = Path::new(".pit");
    if root_dir.exists() {
        println!("Pit repository already exist!");
        return Ok(());
    }

    // Note: ? is an early-return operator
    // It will Check Result:
    //      If its's Ok(()): unwrap it and continue to the next line
    //      If it's Err(msg): Immediately do `return Err(msg);` out of run()
    fs::create_dir_all(root_dir.join("objects"))
        .map_err(|e| format!("failed to create .pit/objects: {e}"))?;
    fs::create_dir_all(root_dir.join("refs").join("heads"))
        .map_err(|e| format!("failed to create .pit/refs/heads: {e}"))?;
    fs::create_dir_all(root_dir.join("refs").join("tags"))
        .map_err(|e| format!("failed to create .pit/refs/heads: {e}"))?;
    fs::create_dir_all(root_dir.join("refs").join("remotes"))
        .map_err(|e| format!("failed to create .pit/refs/heads: {e}"))?;
    fs::write(root_dir.join("HEAD"), "ref: refs/heads/main\n")
        .map_err(|e| format!("failed to create .pit/HEAD: {e}"))?;

    // Explain What are each for:
    // objects/: Store blob, trees, commits, and tags
    // HEAD: Contain reference to the current working head
    // refs/: Contain heads and tags and remote
    // refs/heads/: Store branch tip commit hashes later

    println!("Initialized empty pit repository in .pit/");
    Ok(())
}

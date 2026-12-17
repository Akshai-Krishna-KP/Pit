use std::fs;
use std::path::Path;

pub fn run() -> Result<(), String>{
    // Get the Path to the folder.
    let root_dir = Path::new(".pit");
    if root_dir.exists() {
        println!("Pit repository already exist!");
        return Ok(());
    }
}
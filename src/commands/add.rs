
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::index::{Index, IndexEntry};
use crate::core::objects::{write_object, ObjectType};

/// Recursively collect all file paths under `path`, skipping `.pit`
fn collect_files(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("File '{}' does not exist", path.display()));
    }

    if path.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }

    if path.is_dir() {
        if let Some(name) = path.file_name() {
            if name == ".pit" {
                return Ok(());
            }
        }

        let entries = fs::read_dir(path)
            .map_err(|e| format!("Failed to read dir '{}': {e}", path.display()))?;

        for entry in entries {
            let entry = entry.map_err(|e| format!("Failed to read dir entry: {e}"))?;
            collect_files(&entry.path(), out)?;
        }
    }

    Ok(())
}

// Add command should read the content in the files
// and wrap the content in a blob with header
// Hash it with SHA-1, that gives 40 character hex string
// Compress blob with zlib and split the 40 character 40-> {2(Folder name), 38(Filename)}
// save to .pit/objects/
// update the .pit/index (staging area)
pub fn run(files: &Vec<String>) -> Result<(), String> {
    let object_dir = Path::new(".pit").join("objects");

    // Expand any directories into individual file paths
    let mut file_paths = Vec::new();
    for file in files {
        collect_files(Path::new(file), &mut file_paths)?;
    }

    // Load the index
    let index_path = Path::new(".pit").join("index");
    let mut index = Index::load(&index_path)?;

    for file_path in file_paths {        
        // Get the content of the file
        let content = fs::read(&file_path)
            .map_err(|e| format!("Failed to  read '{}': {e}",  file_path.display()))?;

        // Build, hash, compress, and write blob object
        let hash_bytes = write_object(&object_dir, ObjectType::Blob, &content)?;
        let hash_hex = hex::encode(hash_bytes);

        // Update the index File
        let entry = IndexEntry::from_file(&file_path, hash_bytes)?;
        index.upsert(entry);

        println!("Stored {} -> {hash_hex}", file_path.display());
    }

    // Save the INDEX file
    index.save(&index_path)?;
    Ok(())
}
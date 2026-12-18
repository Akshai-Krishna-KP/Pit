
use std::fs;
use std::path::Path;
use std::collections::BTreeSet;

use crate::core::index::{Index, IndexEntry};
use crate::core::objects::{write_object, ObjectType};
use crate::core::fs::collect_files;
use crate::RepoPaths;

// Add command should read the content in the files
// and wrap the content in a blob with header
// Hash it with SHA-1, that gives 40 character hex string
// Compress blob with zlib and split the 40 character 40-> {2(Folder name), 38(Filename)}
// save to .pit/objects/
// update the .pit/index (staging area)
pub fn run(files: &Vec<String>) -> Result<(), String> {
    let repo = RepoPaths::open();

    // Expand any directories into individual file paths
    let mut file_paths = BTreeSet::new();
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
        let hash_bytes = write_object(&repo.objects_dir, ObjectType::Blob, &content)?;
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
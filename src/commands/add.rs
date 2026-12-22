//! Stage file contents for the next commit.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::RepoPaths;
use crate::core::fs::collect_files;
use crate::core::index::{Index, IndexEntry};
use crate::core::objects::{ObjectType, write_object};

/// Expand the requested paths, store each file as a blob, and update the index.
/// The index remembers which stored version to include in the next commit.
pub fn run(files: &Vec<String>) -> Result<(), String> {
    let repo = RepoPaths::open();

    // Walk directories first. A set keeps the same file from being staged twice.
    let mut file_paths = BTreeSet::new();
    for file in files {
        collect_files(Path::new(file), &mut file_paths)?;
    }

    let index_path = Path::new(".pit").join("index");
    let mut index = Index::load(&index_path)?;

    // Save the bytes separately from the index, which holds their object IDs and file details.
    for file_path in file_paths {
        let content = fs::read(&file_path)
            .map_err(|e| format!("Failed to  read '{}': {e}", file_path.display()))?;

        let hash_bytes = write_object(&repo.objects_dir, ObjectType::Blob, &content)?;
        let hash_hex = hex::encode(hash_bytes);

        let entry = IndexEntry::from_file(&file_path, hash_bytes)?;
        index.upsert(entry);

        println!("Stored {} -> {hash_hex}", file_path.display());
    }

    // Write the updated staging list after all requested files have been processed.
    index.save(&index_path)?;
    Ok(())
}

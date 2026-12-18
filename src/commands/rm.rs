use std::fs;
use std::path::Path;

use crate::RepoPaths;
use crate::core::fs::normalize_path;
use crate::core::index::Index;

pub fn run(files: &[String], cached: bool) -> Result<(), String> {
    if files.is_empty() {
        return Err("No files specified".to_string());
    }

    let repo = RepoPaths::open();
    let mut index = Index::load(&repo.index_file)?;

    for file in files {
        let path = Path::new(file);
        let norm = normalize_path(path);

        // Must be tracked in the index
        if !index.entries.iter().any(|e| e.path == norm) {
            return Err(format!("pathspec '{norm}' did not match any files"));
        }

        // Remove from staging area
        index.remove(&norm);

        // Remove from working tree unless --cached
        if !cached && path.exists() {
            fs::remove_file(path)
                .map_err(|e| format!("Failed to remove '{norm}': {e}"))?;
        }

        println!("rm '{norm}'");
    }

    index.save(&repo.index_file)?;
    Ok(())
}
//! Remove tracked paths from the index and optionally from disk.

use std::fs;
use std::path::Path;

use crate::RepoPaths;
use crate::core::fs::normalize_path;
use crate::core::index::Index;

/// Remove each requested tracked file from staging.
/// With --cached, keep its disk copy; otherwise remove that copy too.
pub fn run(files: &[String], cached: bool) -> Result<(), String> {
    if files.is_empty() {
        return Err("No files specified".to_string());
    }

    let repo = RepoPaths::open();
    let mut index = Index::load(&repo.index_file)?;

    for file in files {
        let path = Path::new(file);
        let norm = normalize_path(path);

        // Refuse paths that are not tracked, rather than deleting arbitrary files.
        if !index.entries.iter().any(|e| e.path == norm) {
            return Err(format!("pathspec '{norm}' did not match any files"));
        }

        index.remove(&norm);

        // Only the index changes when --cached is set.
        if !cached && path.exists() {
            fs::remove_file(path).map_err(|e| format!("Failed to remove '{norm}': {e}"))?;
        }

        println!("rm '{norm}'");
    }

    // Save the new staging list once all requested paths have been processed.
    index.save(&repo.index_file)?;
    Ok(())
}

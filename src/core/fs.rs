use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Normalizes a path to repo-relative with `/` separators and no leading `./`.
pub fn normalize_path(path: &Path) -> String {
    path.strip_prefix(".")
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Recursively collects all file paths under `path`, skipping `.pit` and `.git`.
pub fn collect_files(path: &Path, out: &mut BTreeSet<PathBuf>) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("Path '{}' does not exist", path.display()));
    }

    if path.is_file() {
        out.insert(path.to_path_buf());
        return Ok(());
    }

    if path.is_dir() {
        if let Some(name) = path.file_name() {
            if name == ".pit" || name == ".git" {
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
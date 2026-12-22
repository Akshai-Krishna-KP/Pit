//! Manage branch pointers and HEAD, which says which branch or commit is checked out.
//! These helpers read and write individual reference files; packed references are not handled.

use std::fs;
use std::path::Path;

/// Return the current branch reference, if any, and its commit, if any.
/// HEAD normally names a branch, whose file contains the commit ID. A detached
/// HEAD contains the ID directly. A branch without a commit yet has no ID to return.
pub fn resolve_head(pit_dir: &Path) -> Result<(Option<String>, Option<String>), String> {
    let head_path = pit_dir.join("HEAD");
    let head =
        fs::read_to_string(&head_path).map_err(|e| format!("Failed to read .pit/HEAD: {e}"))?;
    let head = head.trim();

    // A symbolic HEAD points to a reference file rather than to an object directly.
    if let Some(ref_rel) = head.strip_prefix("ref: ") {
        let ref_path = pit_dir.join(ref_rel);
        // An unborn branch is valid: start writes HEAD before any commit or branch file exists.
        let parent = if ref_path.exists() {
            let hash = fs::read_to_string(&ref_path)
                .map_err(|e| format!("Failed to read ref '{ref_rel}': {e}"))?;
            let hash = hash.trim().to_string();
            if hash.is_empty() { None } else { Some(hash) }
        } else {
            None
        };
        Ok((Some(ref_rel.to_string()), parent))
    // A detached checkout stores its commit ID directly in HEAD.
    } else if head.len() == 40 {
        Ok((None, Some(head.to_string())))
    } else {
        Err(format!("Invalid .pit/HEAD content: '{head}'"))
    }
}

/// Walk reference folders and collect their names relative to the starting folder.
/// Nested folders become slash-separated names such as feature/parser. A missing
/// folder simply contributes no names.
fn collect_refs(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<(), String> {
    if !dir.is_dir() {
        return Ok(());
    }

    let entries = fs::read_dir(dir)
        .map_err(|e| format!("Failed to read refs dir '{}': {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Failed to read ref entry: {e}"))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let full = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };

        // Branch names can contain slashes, so one directory level is not enough.
        if path.is_dir() {
            collect_refs(&path, &full, out)?;
        } else if path.is_file() {
            out.push(full);
        }
    }

    Ok(())
}

/// Collect reference names below a folder and sort them for stable output.
pub fn list_refs(dir: &Path) -> Result<Vec<String>, String> {
    let mut refs = Vec::new();
    collect_refs(dir, "", &mut refs)?;
    refs.sort();
    Ok(refs)
}

/// List names below refs/heads, where local branch pointers are kept.
pub fn list_branches(pit_dir: &Path) -> Result<Vec<String>, String> {
    list_refs(&pit_dir.join("refs/heads"))
}

/// Write one reference value, creating missing parent folders first.
/// This overwrites the file directly; it does not acquire a writer lock.
pub fn write_ref(pit_dir: &Path, name: &str, value: &str) -> Result<(), String> {
    let path = pit_dir.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create ref dir: {e}"))?;
    }
    fs::write(path, format!("{value}\n")).map_err(|e| format!("Failed to update ref '{name}': {e}"))
}

/// Advance the current branch, or write HEAD itself when no branch is selected.
pub fn update_head_ref(
    pit_dir: &Path,
    head_ref: Option<&str>,
    commit_hex: &str,
) -> Result<(), String> {
    // Changing a branch tip must not replace a symbolic HEAD with a detached ID.
    write_ref(pit_dir, head_ref.unwrap_or("HEAD"), commit_hex)
}

/// Reject names that fail Pit's basic branch naming checks.
fn validate_branch_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.starts_with('/')
        || name.ends_with('/')
        || name.contains("..")
        || name.contains(' ')
        || name.contains('\\')
    {
        return Err(format!("Invalid branch name: '{name}'"));
    }
    Ok(())
}

/// Create a branch pointer to an existing commit ID without switching to it.
pub fn create_branch(pit_dir: &Path, name: &str, commit_hex: &str) -> Result<(), String> {
    validate_branch_name(name)?;
    let ref_name = format!("refs/heads/{name}");
    let ref_path = pit_dir.join(&ref_name);

    if ref_path.exists() {
        return Err(format!("A branch named '{name}' already exists"));
    }

    write_ref(pit_dir, &ref_name, commit_hex)
}

/// Remove a branch pointer, but refuse to delete the branch currently selected by HEAD.
pub fn delete_branch(pit_dir: &Path, name: &str) -> Result<(), String> {
    let (head_ref, _) = resolve_head(pit_dir)?;
    // Deleting the checked-out branch would leave HEAD pointing to a missing branch.
    if head_ref.as_deref() == Some(&format!("refs/heads/{name}")) {
        return Err(format!("Cannot delete branch '{name}' while checked out"));
    }

    let ref_path = pit_dir.join("refs/heads").join(name);
    if !ref_path.exists() {
        return Err(format!("Branch '{name}' not found"));
    }

    fs::remove_file(ref_path).map_err(|e| format!("Failed to delete branch '{name}': {e}"))?;

    Ok(())
}

/// Read the commit ID from a local branch file and require the expected 40-character length.
pub fn read_branch(pit_dir: &Path, name: &str) -> Result<String, String> {
    let ref_path = pit_dir.join("refs").join("heads").join(name);
    if !ref_path.exists() {
        return Err(format!("Branch '{name}' not found"));
    }

    let hash = fs::read_to_string(&ref_path)
        .map_err(|e| format!("Failed to read branch '{name}': {e}"))?;
    let hash = hash.trim().to_string();
    if hash.len() != 40 {
        return Err(format!(
            "Corrupted branch ref '{name}': invalid hash '{hash}'"
        ));
    }

    Ok(hash)
}

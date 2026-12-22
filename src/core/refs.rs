use std::fs;
use std::path::Path;

/// Reads `.pit/HEAD`, returning `(optional_ref_path, optional_parent_commit_hex)`.
pub fn resolve_head(pit_dir: &Path) -> Result<(Option<String>, Option<String>), String> {
    let head_path = pit_dir.join("HEAD");
    let head =
        fs::read_to_string(&head_path).map_err(|e| format!("Failed to read .pit/HEAD: {e}"))?;
    let head = head.trim();

    if let Some(ref_rel) = head.strip_prefix("ref: ") {
        let ref_path = pit_dir.join(ref_rel);
        let parent = if ref_path.exists() {
            let hash = fs::read_to_string(&ref_path)
                .map_err(|e| format!("Failed to read ref '{ref_rel}': {e}"))?;
            let hash = hash.trim().to_string();
            if hash.is_empty() { None } else { Some(hash) }
        } else {
            None
        };
        Ok((Some(ref_rel.to_string()), parent))
    } else if head.len() == 40 {
        // Detached HEAD pointing straight at a commit hash
        Ok((None, Some(head.to_string())))
    } else {
        Err(format!("Invalid .pit/HEAD content: '{head}'"))
    }
}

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

        if path.is_dir() {
            collect_refs(&path, &full, out)?;
        } else if path.is_file() {
            out.push(full);
        }
    }

    Ok(())
}

/// Lists reference names relative to `dir`, including nested names.
pub fn list_refs(dir: &Path) -> Result<Vec<String>, String> {
    let mut refs = Vec::new();
    collect_refs(dir, "", &mut refs)?;
    refs.sort();
    Ok(refs)
}

pub fn list_branches(pit_dir: &Path) -> Result<Vec<String>, String> {
    list_refs(&pit_dir.join("refs/heads"))
}

/// Writes a reference value, including symbolic HEAD values.
pub fn write_ref(pit_dir: &Path, name: &str, value: &str) -> Result<(), String> {
    let path = pit_dir.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create ref dir: {e}"))?;
    }
    fs::write(path, format!("{value}\n")).map_err(|e| format!("Failed to update ref '{name}': {e}"))
}

/// Advances the current branch, or HEAD itself when detached.
pub fn update_head_ref(
    pit_dir: &Path,
    head_ref: Option<&str>,
    commit_hex: &str,
) -> Result<(), String> {
    write_ref(pit_dir, head_ref.unwrap_or("HEAD"), commit_hex)
}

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

pub fn create_branch(pit_dir: &Path, name: &str, commit_hex: &str) -> Result<(), String> {
    validate_branch_name(name)?;
    let ref_name = format!("refs/heads/{name}");
    let ref_path = pit_dir.join(&ref_name);

    if ref_path.exists() {
        return Err(format!("A branch named '{name}' already exists"));
    }

    write_ref(pit_dir, &ref_name, commit_hex)
}

pub fn delete_branch(pit_dir: &Path, name: &str) -> Result<(), String> {
    let (head_ref, _) = resolve_head(pit_dir)?;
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

/// Reads the 40-char commit hash that local branch `name` points to.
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

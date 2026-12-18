use std::fs;
use std::path::Path;

/// Reads `.pit/HEAD`, returning `(optional_ref_path, optional_parent_commit_hex)`.
pub fn resolve_head(pit_dir: &Path) -> Result<(Option<String>, Option<String>), String> {
    let head_path = pit_dir.join("HEAD");
    let head = fs::read_to_string(&head_path)
        .map_err(|e| format!("Failed to read .pit/HEAD: {e}"))?;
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
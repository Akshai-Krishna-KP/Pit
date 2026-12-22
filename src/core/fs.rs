use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::core::ignore::PitIgnore;

/// Normalizes a path to repo-relative with `/` separators and no leading `./`.
pub fn normalize_path(path: &Path) -> String {
    path.strip_prefix(".")
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn collect_files_inner(
    path: &Path,
    ignore: &PitIgnore,
    explicit: bool,
    out: &mut BTreeSet<PathBuf>,
) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("Path '{}' does not exist", path.display()));
    }

    let is_dir = path.is_dir();

    // Skip repo internals always
    if is_dir && path.file_name().is_some_and(|name| name == ".pit") {
        return Ok(());
    }

    // Apply `.Pitignore` during directory traversal (never block an explicitly named file)
    if !explicit && ignore.is_ignored(&normalize_path(path), is_dir) {
        return Ok(());
    }

    if path.is_file() {
        out.insert(path.to_path_buf());
        return Ok(());
    }

    if is_dir {
        let entries = fs::read_dir(path)
            .map_err(|e| format!("Failed to read dir '{}': {e}", path.display()))?;

        for entry in entries {
            let entry = entry.map_err(|e| format!("Failed to read dir entry: {e}"))?;
            collect_files_inner(&entry.path(), ignore, false, out)?;
        }
    }

    Ok(())
}

/// Recursively collects all non-ignored file paths under `path`, skipping `.pit`
pub fn collect_files(path: &Path, out: &mut BTreeSet<PathBuf>) -> Result<(), String> {
    let ignore = PitIgnore::load(Path::new("."));
    collect_files_inner(path, &ignore, true, out)
}

/// Returns the Git file mode (`120000` symlink, `100755` exec, `100644` regular file).
pub fn file_mode(meta: &fs::Metadata) -> u32 {
    if meta.file_type().is_symlink() {
        0o120000
    } else if meta.mode() & 0o111 != 0 {
        0o100755
    } else {
        0o100644
    }
}

/// Writes raw bytes to `path` (creating parent dirs) and sets Unix permissions (`0o755` / `0o644`).
pub fn write_bytes(path: &Path, content: &[u8], mode: u32) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
    }
    fs::write(path, content).map_err(|e| format!("Failed to write '{}': {e}", path.display()))?;

    let perm = if mode == 0o100755 { 0o755 } else { 0o644 };
    fs::set_permissions(path, fs::Permissions::from_mode(perm))
        .map_err(|e| format!("Failed to set permissions on '{}': {e}", path.display()))?;

    Ok(())
}

/// Deletes empty parent directories left behind after removing a file (stops at repo root).
pub fn remove_empty_parents(path: &Path) {
    let mut current = path.parent();
    while let Some(dir) = current {
        if dir.as_os_str().is_empty() || dir == Path::new(".") {
            break;
        }
        if fs::remove_dir(dir).is_err() {
            break;
        }
        current = dir.parent();
    }
}

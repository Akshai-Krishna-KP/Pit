//! Small filesystem helpers shared by commands: collect paths, read modes, and write files.

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::core::ignore::PitIgnore;

/// Remove a leading ./ and use forward slashes. This does not resolve absolute paths or .. parts.
pub fn normalize_path(path: &Path) -> String {
    path.strip_prefix(".")
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Walk a selected path and collect files without duplicates.
/// Always leave .pit alone. Ignore rules apply to paths discovered while walking,
/// but an explicitly selected file is allowed even if its name matches a rule.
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

    // Never stage repository history or the staging index as working files.
    if is_dir && path.file_name().is_some_and(|name| name == ".pit") {
        return Ok(());
    }

    // An explicit file argument takes priority over the ignore file.
    if !explicit && ignore.is_ignored(&normalize_path(path), is_dir) {
        return Ok(());
    }

    // The set removes duplicates when overlapping directory arguments find the same file.
    if path.is_file() {
        out.insert(path.to_path_buf());
        return Ok(());
    }

    // Only discovered children lose the explicit-argument exception.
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

/// Load the root .pitignore rules and collect the selected path's files into a sorted set.
pub fn collect_files(path: &Path, out: &mut BTreeSet<PathBuf>) -> Result<(), String> {
    let ignore = PitIgnore::load(Path::new("."));
    collect_files_inner(path, &ignore, true, out)
}

/// Translate Unix metadata into the repository mode for a symlink, executable, or regular file.
pub fn file_mode(meta: &fs::Metadata) -> u32 {
    if meta.file_type().is_symlink() {
        0o120000
    } else if meta.mode() & 0o111 != 0 {
        0o100755
    } else {
        0o100644
    }
}

/// Create missing parent directories, write the bytes, and set ordinary file permissions.
pub fn write_bytes(path: &Path, content: &[u8], mode: u32) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create dir '{}': {e}", parent.display()))?;
    }
    fs::write(path, content).map_err(|e| format!("Failed to write '{}': {e}", path.display()))?;

    // Only executable regular files get executable permissions; other modes use 0644 here.
    let perm = if mode == 0o100755 { 0o755 } else { 0o644 };
    fs::set_permissions(path, fs::Permissions::from_mode(perm))
        .map_err(|e| format!("Failed to set permissions on '{}': {e}", path.display()))?;

    Ok(())
}

/// After a file is removed, walk upward and remove empty directories.
/// Stop at . or an empty path, or as soon as a directory cannot be removed.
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

//! Read and update simple section/key settings such as `[user]` name and email.

use std::fs;
use std::path::{Path, PathBuf};

/// Find ~/.pitconfig when HOME is available.
pub fn global_config_path() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(|home| Path::new(&home).join(".pitconfig"))
}

/// Prefer a repository setting, then fall back to the same key in the global file.
pub fn effective_config_value(local: &Path, section: &str, key: &str) -> Option<String> {
    read_config_value(local, section, key).or_else(|| {
        global_config_path()
            .as_deref()
            .and_then(|path| read_config_value(path, section, key))
    })
}

/// Split a key such as user.name into nonempty section and field names.
pub fn parse_config_key(full_key: &str) -> Result<(&str, &str), String> {
    let (section, key) = full_key
        .split_once('.')
        .ok_or_else(|| format!("Invalid config key '{full_key}' (expected section.key)"))?;
    if section.is_empty() || key.is_empty() {
        return Err(format!(
            "Invalid config key '{full_key}' (expected section.key)"
        ));
    }
    Ok((section, key))
}

/// Find the first matching key inside the requested section.
/// Skip blank lines and comment lines. A missing or unreadable file is treated
/// as having no value, letting callers try another source.
pub fn read_config_value(path: &Path, section: &str, key: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let target_header = format!("[{section}]");
    let mut in_section = false;

    // Only key/value lines inside the requested [section] are candidates.
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_section = trimmed == target_header;
            continue;
        }
        if in_section
            && let Some((k, v)) = trimmed.split_once('=')
            && k.trim() == key
        {
            return Some(v.trim().to_string());
        }
    }
    None
}

/// Set one setting while keeping the other lines of the file.
/// Replace an existing key, insert a missing key into its section, or add a new
/// section. Create parent directories before saving the complete text.
pub fn write_config_value(
    path: &Path,
    section: &str,
    key: &str,
    value: &str,
) -> Result<(), String> {
    let target_header = format!("[{section}]");
    let content = fs::read_to_string(path).unwrap_or_default();

    // Keep the original lines so unrelated settings and comments can stay in place.
    let mut lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
    let mut in_section = false;
    let mut section_found = false;
    let mut section_end = lines.len();
    let mut key_updated = false;

    // Find the section and remember its end in case a new key has to be inserted.
    for (i, line) in lines.iter_mut().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_section {
                section_end = i;
                break;
            }
            if trimmed == target_header {
                in_section = true;
                section_found = true;
            }
            continue;
        }
        // Once the key is found, replace just that line and stop searching.
        if in_section
            && let Some((k, _)) = trimmed.split_once('=')
            && k.trim() == key
        {
            *line = format!("\t{key} = {value}");
            key_updated = true;
            break;
        }
    }

    // A missing key needs a new line; a missing section needs its header as well.
    if !key_updated {
        if section_found {
            lines.insert(section_end, format!("\t{key} = {value}"));
        } else {
            lines.push(target_header);
            lines.push(format!("\t{key} = {value}"));
        }
    }

    // The settings file may be the first file created in this metadata directory.
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
    }

    let output = format!("{}\n", lines.join("\n"));
    fs::write(path, output)
        .map_err(|e| format!("Failed to write config '{}': {e}", path.display()))?;

    Ok(())
}

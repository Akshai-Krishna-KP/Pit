use std::fs;
use std::path::{Path, PathBuf};

/// Returns the global config path (`~/.pitconfig`).
pub fn global_config_path() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(|home| Path::new(&home).join(".pitconfig"))
}

/// Looks up a local value, falling back to the global configuration.
pub fn effective_config_value(local: &Path, section: &str, key: &str) -> Option<String> {
    read_config_value(local, section, key).or_else(|| {
        global_config_path()
            .as_deref()
            .and_then(|path| read_config_value(path, section, key))
    })
}

/// Splits `"user.name"` into `("user", "name")`.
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

/// Reads a key from an INI-style Git config file, e.g. section = "user", key = "name".
pub fn read_config_value(path: &Path, section: &str, key: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let target_header = format!("[{section}]");
    let mut in_section = false;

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

/// Sets `section.key = value` in an INI-style config file, updating in place if present.
pub fn write_config_value(
    path: &Path,
    section: &str,
    key: &str,
    value: &str,
) -> Result<(), String> {
    let target_header = format!("[{section}]");
    let content = fs::read_to_string(path).unwrap_or_default();

    let mut lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
    let mut in_section = false;
    let mut section_found = false;
    let mut section_end = lines.len();
    let mut key_updated = false;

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
        if in_section
            && let Some((k, _)) = trimmed.split_once('=')
            && k.trim() == key
        {
            *line = format!("\t{key} = {value}");
            key_updated = true;
            break;
        }
    }

    if !key_updated {
        if section_found {
            lines.insert(section_end, format!("\t{key} = {value}"));
        } else {
            lines.push(target_header);
            lines.push(format!("\t{key} = {value}"));
        }
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
    }

    let output = format!("{}\n", lines.join("\n"));
    fs::write(path, output)
        .map_err(|e| format!("Failed to write config '{}': {e}", path.display()))?;

    Ok(())
}

use std::fs;
use std::path::{Path, PathBuf};

/// Resolves `user.name` and `user.email` with Git's exact precedence:
/// 1. Environment variable (`PIT_AUTHOR_NAME` / `PIT_AUTHOR_EMAIL`)
/// 2. Local config (`.pit/config`)
/// 3. Global config (`~/.pitconfig`)
pub fn read_author(pit_dir: &Path) -> Result<(String, String), String> {
    let local = pit_dir.join("config");
    let global = std::env::var("HOME")
        .ok()
        .map(|home| Path::new(&home).join(".pitconfig"));

    let lookup = |env_key: &str, cfg_key: &str| {
        std::env::var(env_key)
            .ok()
            .filter(|v| !v.is_empty())
            .or_else(|| read_config_value(&local, "user", cfg_key))
            .or_else(|| {
                global
                    .as_deref()
                    .and_then(|p| read_config_value(p, "user", cfg_key))
            })
    };

    let name = lookup("PIT_AUTHOR_NAME", "name")
        .ok_or("Missing author name (set PIT_AUTHOR_NAME or user.name in config)")?;
    let email = lookup("PIT_AUTHOR_EMAIL", "email")
        .ok_or("Missing author email (set PIT_AUTHOR_EMAIL or user.email in config)")?;

    Ok((name, email))
}

/// Returns the global config path (`~/.pitconfig`).
pub fn global_config_path() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(|home| Path::new(&home).join(".pitconfig"))
}

/// Splits `"user.name"` into `("user", "name")`.
pub fn parse_config_key(full_key: &str) -> Result<(&str, &str), String> {
    let (section, key) = full_key
        .split_once('.')
        .ok_or_else(|| format!("Invalid config key '{full_key}' (expected section.key)"))?;
    if section.is_empty() || key.is_empty() {
        return Err(format!("Invalid config key '{full_key}' (expected section.key)"));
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
        if in_section {
            if let Some((k, v)) = trimmed.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim().to_string());
                }
            }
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
        if in_section {
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim() == key {
                    *line = format!("\t{key} = {value}");
                    key_updated = true;
                    break;
                }
            }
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
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config dir: {e}"))?;
    }

    let output = format!("{}\n", lines.join("\n"));
    fs::write(path, output)
        .map_err(|e| format!("Failed to write config '{}': {e}", path.display()))?;

    Ok(())
}
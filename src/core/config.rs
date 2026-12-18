use std::fs;
use std::path::Path;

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

/// Reads a key from an INI-style Git config file, e.g. section = "user", key = "name".
fn read_config_value(path: &Path, section: &str, key: &str) -> Option<String> {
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
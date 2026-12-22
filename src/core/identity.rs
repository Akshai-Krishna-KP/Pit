use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::config::effective_config_value;

/// Formats an identity with the current UTC timestamp for commits and tags.
pub fn current_identity(pit_dir: &Path) -> Result<String, String> {
    let (name, email) = read_author(pit_dir)?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("System clock error: {error}"))?
        .as_secs();
    Ok(format!("{name} <{email}> {timestamp} +0000"))
}

/// Resolves `user.name` and `user.email` with PIT precedence:
/// 1. Environment variable (`PIT_AUTHOR_NAME` / `PIT_AUTHOR_EMAIL`)
/// 2. Local config (`.pit/config`)
/// 3. Global config (`~/.pitconfig`)
fn read_author(pit_dir: &Path) -> Result<(String, String), String> {
    let local = pit_dir.join("config");
    let lookup = |env_key: &str, cfg_key: &str| {
        std::env::var(env_key)
            .ok()
            .filter(|value| !value.is_empty())
            .or_else(|| effective_config_value(&local, "user", cfg_key))
    };

    let name = lookup("PIT_AUTHOR_NAME", "name")
        .ok_or("Missing author name (set PIT_AUTHOR_NAME or user.name in config)")?;
    let email = lookup("PIT_AUTHOR_EMAIL", "email")
        .ok_or("Missing author email (set PIT_AUTHOR_EMAIL or user.email in config)")?;

    Ok((name, email))
}

//! Choose an author name and email, then format the identity stored in commits and tags.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::config::effective_config_value;

/// Add the current Unix time and UTC offset to the configured author identity.
pub fn current_identity(pit_dir: &Path) -> Result<String, String> {
    let (name, email) = read_author(pit_dir)?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("System clock error: {error}"))?
        .as_secs();
    Ok(format!("{name} <{email}> {timestamp} +0000"))
}

/// Look up name and email separately.
/// A nonempty PIT_AUTHOR_* variable wins; otherwise try local settings, then global
/// settings. Return an error if either part is missing.
fn read_author(pit_dir: &Path) -> Result<(String, String), String> {
    let local = pit_dir.join("config");
    // The two fields use the same precedence, but one may come from a different source.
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

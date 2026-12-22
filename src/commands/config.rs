//! Read or update repository and user configuration values.

use crate::RepoPaths;
use crate::core::config::{
    effective_config_value, global_config_path, parse_config_key, read_config_value,
    write_config_value,
};

/// Split a section.key setting, then read it or write the supplied value.
/// Normal reads prefer local settings and fall back to global settings.
pub fn run(key: &str, value: Option<&str>, global: bool) -> Result<(), String> {
    let (section, field) = parse_config_key(key)?;
    let repo = RepoPaths::open();

    // A supplied value means write. Choose the local file unless --global was requested.
    if let Some(val) = value {
        let target = if global {
            global_config_path().ok_or("HOME environment variable not set")?
        } else {
            repo.config_file
        };
        write_config_value(&target, section, field, val)?;
        return Ok(());
    }

    // Without a value, look up the setting and print it if present.
    let found = if global {
        global_config_path()
            .as_deref()
            .and_then(|p| read_config_value(p, section, field))
    } else {
        effective_config_value(&repo.config_file, section, field)
    };

    match found {
        Some(val) => {
            println!("{val}");
            Ok(())
        }
        None => Err(format!("Config key '{key}' not found")),
    }
}

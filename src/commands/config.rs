use crate::RepoPaths;
use crate::core::config::{
    global_config_path,
    parse_config_key,
    read_config_value,
    write_config_value,
};


pub fn run (key: &str, value: Option<&str>, global: bool) -> Result<(), String> {
    let (section, field) = parse_config_key(key)?;
    let repo = RepoPaths::open();

    // pit config [--global] user.name "<Name>"
    if let Some(val) = value {
        let target = if global {
            global_config_path().ok_or("HOME environment variable not set")?
        }
        else {
            repo.config_file
        };
        write_config_value(&target, section, field, val)?;
        return Ok(());
    }

    // pit config [--global] user.name
    let found = if global {
        global_config_path()
            .as_deref()
            .and_then(|p| read_config_value(p, section, field))
    }
    else {
        read_config_value(&repo.config_file, section, field)
            .or_else(|| {
                global_config_path()
                    .as_deref()
                    .and_then(|p| read_config_value(p, section, field))
            })
    };

    match found {
        Some(val) => {
            println!("{val}");
            Ok(())
        }
        None => Err(format!("Config key '{key}' not found")),
    }
}
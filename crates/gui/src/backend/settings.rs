use crate::globals::*;
use airgorah_common::deps;
use airgorah_common::types::Settings;

use std::path::{Path, PathBuf};

/// Per-user config path (`$XDG_CONFIG_HOME/airgorah/config.toml`, falling back to
/// `~/.config/...`).
fn user_config_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;

    Some(base.join("airgorah").join("config.toml"))
}

/// Load settings from the user config file, falling back to the built-in
/// defaults when it does not exist yet.
pub fn load_settings() {
    let mut settings = Settings::default();

    if let Some(path) = user_config_path()
        && let Ok(content) = std::fs::read_to_string(&path)
        && let Ok(user) = toml::from_str::<Settings>(&content)
    {
        settings = user;
    }

    if settings.kill_network_manager && !deps::is_installed(deps::SYSTEMCTL) {
        settings.kill_network_manager = false;
    }

    log::debug!("settings loaded");

    *SETTINGS.lock().unwrap() = settings;
}

fn write_settings(path: &Path, settings: &Settings) -> Result<(), String> {
    let contents = toml::to_string(settings).map_err(|err| err.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|err| format!("Could not create {}: {err}", dir.display()))?;
    }
    std::fs::write(path, contents)
        .map_err(|err| format!("Could not write {}: {err}", path.display()))
}

/// Save settings to the user config file.
pub fn save_settings(mut settings: Settings) -> Result<(), String> {
    if settings.kill_network_manager && !deps::is_installed(deps::SYSTEMCTL) {
        settings.kill_network_manager = false;
    }

    let path = user_config_path().ok_or("Could not determine the settings file location")?;
    write_settings(&path, &settings)?;
    log::debug!("settings saved into '{}'", path.display());
    *SETTINGS.lock().unwrap() = settings;
    Ok(())
}

/// Get the current settings.
pub fn get_settings() -> Settings {
    SETTINGS.lock().unwrap().clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_retry_after_a_failed_settings_write() {
        let dir =
            nix::unistd::mkdtemp(&std::env::temp_dir().join("airgorah-settings-XXXXXX")).unwrap();
        let path = dir.join("config.toml");
        let settings = Settings {
            display_hidden_ap: true,
            ..Default::default()
        };

        // A directory at the file path forces a write error, even when run as root.
        std::fs::create_dir(&path).unwrap();
        assert!(write_settings(&path, &settings).is_err());
        std::fs::remove_dir(&path).unwrap();

        write_settings(&path, &settings).unwrap();
        let contents = std::fs::read_to_string(&path).unwrap();
        let saved: Settings = toml::from_str(&contents).unwrap();
        assert!(saved.display_hidden_ap);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

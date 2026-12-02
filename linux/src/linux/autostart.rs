//! "Launch at Login": an XDG autostart entry in `~/.config/autostart`.

use shotmate::{autostart, settings};
use std::io;
use std::path::PathBuf;

fn entry_path() -> Option<PathBuf> {
    let config = settings::config_dir(std::env::var("XDG_CONFIG_HOME").ok().as_deref(), std::env::var("HOME").ok().as_deref())?;
    Some(autostart::autostart_path(&config))
}

pub fn is_enabled() -> bool {
    entry_path().is_some_and(|p| p.is_file())
}

pub fn set_enabled(enabled: bool) -> io::Result<()> {
    let path = entry_path().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home directory"))?;
    if !enabled {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, autostart::desktop_entry(&exe.to_string_lossy()))
}

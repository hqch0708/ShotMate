//! The XDG autostart entry that implements "Launch at Login".

use std::path::{Path, PathBuf};

pub const AUTOSTART_FILE_NAME: &str = "shotmate.desktop";

/// `<config>/autostart/shotmate.desktop`
pub fn autostart_path(config_dir: &Path) -> PathBuf {
    config_dir.join("autostart").join(AUTOSTART_FILE_NAME)
}

/// Quotes an executable path for the `Exec` key, following the Desktop Entry spec: paths
/// with spaces or special characters go in double quotes, and `"`, `` ` ``, `$` and `\`
/// inside them are backslash-escaped (and `%` doubled, since it starts a field code).
pub fn quote_exec(path: &str) -> String {
    let needs_quotes = path.chars().any(|c| " \t\n\"'\\><~|&;$*?#()`".contains(c));
    let escaped: String = path
        .chars()
        .flat_map(|c| match c {
            '"' | '`' | '$' | '\\' => vec!['\\', c],
            '%' => vec!['%', '%'],
            _ => vec![c],
        })
        .collect();
    if needs_quotes { format!("\"{escaped}\"") } else { escaped }
}

pub fn desktop_entry(exec_path: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=ShotMate\n\
         Comment=Capture, mark up and copy screenshots\n\
         Exec={}\n\
         Icon=io.github.shimentosh.ShotMate\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n\
         X-GNOME-Autostart-Delay=3\n",
        quote_exec(exec_path)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_in_config_dir() {
        assert_eq!(
            autostart_path(Path::new("/home/u/.config")),
            PathBuf::from("/home/u/.config/autostart/shotmate.desktop")
        );
    }

    #[test]
    fn exec_quoting() {
        assert_eq!(quote_exec("/usr/bin/shotmate"), "/usr/bin/shotmate");
        assert_eq!(quote_exec("/home/me/my apps/shotmate"), "\"/home/me/my apps/shotmate\"");
        assert_eq!(quote_exec("/opt/a$b/shotmate"), "\"/opt/a\\$b/shotmate\"");
        assert_eq!(quote_exec("/opt/100%/shotmate"), "/opt/100%%/shotmate");
    }

    #[test]
    fn entry_is_a_valid_autostart_file() {
        let entry = desktop_entry("/usr/bin/shotmate");
        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("\nExec=/usr/bin/shotmate\n"));
        assert!(entry.contains("X-GNOME-Autostart-enabled=true"));
    }
}

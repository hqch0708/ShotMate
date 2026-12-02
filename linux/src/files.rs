//! Naming and placing saved screenshots.

use std::path::{Path, PathBuf};

/// `ShotMate yyyy-MM-dd 'at' HH.mm.ss.png`
pub fn default_file_name(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> String {
    format!("ShotMate {year:04}-{month:02}-{day:02} at {hour:02}.{minute:02}.{second:02}.png")
}

/// Returns `dir/name`, or `dir/name (2).png`, `(3)`… when that file already exists.
pub fn unique_path(dir: &Path, name: &str, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let candidate = dir.join(name);
    if !exists(&candidate) {
        return candidate;
    }
    let stem = Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    let extension = Path::new(name).extension().and_then(|s| s.to_str()).unwrap_or("png");
    (2u32..)
        .map(|index| dir.join(format!("{stem} ({index}).{extension}")))
        .find(|path| !exists(path))
        .expect("an unused file name exists")
}

/// First existing directory among the last-used folder, Pictures, Desktop and home.
pub fn choose_directory(
    last_used: Option<&Path>,
    pictures: Option<&Path>,
    desktop: Option<&Path>,
    home: Option<&Path>,
    is_dir: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    [last_used, pictures, desktop, home]
        .into_iter()
        .flatten()
        .find(|dir| is_dir(dir))
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn file_name_format() {
        assert_eq!(default_file_name(2026, 3, 7, 9, 5, 1), "ShotMate 2026-03-07 at 09.05.01.png");
    }

    #[test]
    fn unique_path_appends_counter_before_extension() {
        let dir = Path::new("/pics");
        let existing: HashSet<PathBuf> = ["/pics/a.png", "/pics/a (2).png", "/pics/a (3).png"].iter().map(PathBuf::from).collect();
        let exists = |p: &Path| existing.contains(p);
        assert_eq!(unique_path(dir, "b.png", exists), PathBuf::from("/pics/b.png"));
        assert_eq!(unique_path(dir, "a.png", exists), PathBuf::from("/pics/a (4).png"));
    }

    #[test]
    fn directory_preference_order() {
        let existing = |p: &Path| p == Path::new("/home/u/Desktop") || p == Path::new("/home/u");
        let (pictures, desktop, home) = (Path::new("/home/u/Pictures"), Path::new("/home/u/Desktop"), Path::new("/home/u"));
        assert_eq!(
            choose_directory(Some(Path::new("/gone")), Some(pictures), Some(desktop), Some(home), existing),
            Some(PathBuf::from("/home/u/Desktop"))
        );
        assert_eq!(choose_directory(None, Some(pictures), None, Some(home), existing), Some(PathBuf::from("/home/u")));
        assert_eq!(choose_directory(None, None, None, None, existing), None);
    }
}

//! Writing screenshots as PNG files, remembering the last folder used.

use super::draw::RenderedScreenshot;
use gtk4::glib;
use shotmate::files;
use shotmate::settings::Settings;
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum SaveError {
    Encoding,
    Write(PathBuf),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Encoding => f.write_str("ShotMate couldn't prepare the image. Please try again."),
            Self::Write(path) => {
                let folder = path.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("that folder");
                write!(f, "ShotMate couldn't save to “{folder}”. Check that the folder exists and you can write to it.")
            }
        }
    }
}

/// Last used folder, else Pictures, Desktop, then home.
pub fn default_directory(settings: &Settings) -> PathBuf {
    let pictures = glib::user_special_dir(glib::UserDirectory::Pictures);
    let desktop = glib::user_special_dir(glib::UserDirectory::Desktop);
    let home = glib::home_dir();
    files::choose_directory(
        settings.last_save_directory.as_deref(),
        pictures.as_deref(),
        desktop.as_deref(),
        Some(&home),
        Path::is_dir,
    )
    .unwrap_or(home)
}

pub fn default_file_name() -> String {
    let now = glib::DateTime::now_local().expect("local time is available");
    files::default_file_name(
        now.year(),
        now.month() as u32,
        now.day_of_month() as u32,
        now.hour() as u32,
        now.minute() as u32,
        now.second() as u32,
    )
}

/// Saves without asking, into the default folder.
pub fn save_to_default_location(settings: &Settings, screenshot: &RenderedScreenshot) -> Result<PathBuf, SaveError> {
    let path = files::unique_path(&default_directory(settings), &default_file_name(), Path::exists);
    write(screenshot, &path)?;
    Ok(path)
}

pub fn write(screenshot: &RenderedScreenshot, path: &Path) -> Result<(), SaveError> {
    let png = screenshot.png_bytes();
    if png.is_empty() {
        return Err(SaveError::Encoding);
    }
    std::fs::write(path, png.as_ref()).map_err(|_| SaveError::Write(path.to_path_buf()))
}

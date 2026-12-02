use super::draw::RenderedScreenshot;
use gtk4::gdk;
use gtk4::prelude::*;

/// Puts the screenshot on the clipboard as `image/png` (plus a texture for GTK apps).
///
/// The clipboard keeps asking this process for the data until something else is copied,
/// which is why ShotMate stays running in the tray after the overlay closes.
pub fn copy(screenshot: &RenderedScreenshot) -> Result<(), String> {
    let display = gdk::Display::default().ok_or("No display is available.")?;
    let png = gdk::ContentProvider::for_bytes("image/png", &screenshot.png_bytes());
    let texture = gdk::ContentProvider::for_value(&screenshot.texture().to_value());
    let provider = gdk::ContentProvider::new_union(&[png, texture]);
    display
        .clipboard()
        .set_content(Some(&provider))
        .map_err(|_| "ShotMate couldn't put the image on the clipboard.".to_string())
}

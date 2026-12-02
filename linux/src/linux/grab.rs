//! Getting the pixels: x11rb `GetImage` on X11, the Screenshot portal on Wayland.

use gtk4::cairo::{Format, ImageSurface};
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use shotmate::geometry::{Point, Rect};
use shotmate::layout;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, ImageFormat, ImageOrder};

#[derive(Debug)]
pub enum CaptureError {
    /// The user (or the desktop) refused screenshot access.
    Denied,
    /// No way to capture on this desktop.
    Unsupported(String),
    Failed(String),
    TimedOut,
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Denied => f.write_str(
                "ShotMate needs permission to take screenshots. Run the capture again and choose Allow in the \
                 system dialog; if you denied it earlier, re-enable it in Settings › Privacy › Screenshots.",
            ),
            Self::Unsupported(reason) => write!(f, "ShotMate can't capture the screen on this desktop. {reason}"),
            Self::Failed(reason) => write!(f, "ShotMate couldn't capture the screen. {reason}"),
            Self::TimedOut => f.write_str("Capturing the screen took too long."),
        }
    }
}

/// The whole desktop as one image, frozen at capture time.
pub struct DesktopShot {
    pub surface: ImageSurface,
    /// Area the image covers, in logical points.
    pub desktop: Rect,
    /// Pointer position in logical points, when the display server lets us ask.
    pub pointer: Option<Point>,
}

/// Longest a capture may take, so one stalled request can't leave the shortcut dead.
const X11_TIMEOUT: Duration = Duration::from_secs(5);
/// The portal may show a permission prompt the first time, so it gets much longer.
const PORTAL_TIMEOUT: Duration = Duration::from_secs(60);

pub async fn capture(wayland: bool, monitors: &[(gdk::Monitor, Rect)]) -> Result<DesktopShot, CaptureError> {
    let result = if wayland {
        glib::future_with_timeout(PORTAL_TIMEOUT, capture_wayland(monitors)).await
    } else {
        glib::future_with_timeout(X11_TIMEOUT, capture_x11(monitors)).await
    };
    result.unwrap_or(Err(CaptureError::TimedOut))
}

// MARK: - X11

struct X11Grab {
    data: Vec<u8>,
    width: u32,
    height: u32,
    pointer: Option<(i32, i32)>,
}

fn grab_x11_root() -> Result<X11Grab, String> {
    let (conn, screen_num) = x11rb::connect(None).map_err(|e| format!("Can't connect to the X server: {e}"))?;
    let setup = conn.setup();
    let screen = &setup.roots[screen_num];
    let depth = screen.root_depth;
    let bits_per_pixel = setup.pixmap_formats.iter().find(|f| f.depth == depth).map(|f| f.bits_per_pixel);
    if bits_per_pixel != Some(32) || setup.image_byte_order != ImageOrder::LSB_FIRST {
        return Err(format!("Unsupported X11 pixel format (depth {depth})."));
    }

    let (width, height) = (screen.width_in_pixels, screen.height_in_pixels);
    let mut data = Vec::with_capacity(width as usize * height as usize * 4);
    // Fetch in bands so no single reply is enormous on multi-monitor 4K setups.
    let rows_per_request = (8 * 1024 * 1024 / (u32::from(width) * 4)).clamp(1, u32::from(height)) as u16;
    let mut y = 0u16;
    while y < height {
        let rows = rows_per_request.min(height - y);
        let reply = conn
            .get_image(ImageFormat::Z_PIXMAP, screen.root, 0, y as i16, width, rows, !0)
            .map_err(|e| e.to_string())?
            .reply()
            .map_err(|e| format!("The X server refused the screen grab: {e}"))?;
        data.extend_from_slice(&reply.data);
        y += rows;
    }
    if data.len() != width as usize * height as usize * 4 {
        return Err("The X server returned an unexpected image size.".into());
    }

    let pointer = conn
        .query_pointer(screen.root)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .map(|p| (i32::from(p.root_x), i32::from(p.root_y)));
    Ok(X11Grab { data, width: u32::from(width), height: u32::from(height), pointer })
}

async fn capture_x11(monitors: &[(gdk::Monitor, Rect)]) -> Result<DesktopShot, CaptureError> {
    let grab = gio::spawn_blocking(grab_x11_root)
        .await
        .map_err(|_| CaptureError::Failed("The capture thread crashed.".into()))?
        .map_err(CaptureError::Failed)?;

    // GDK reports X11 monitors in logical points; the root window is in device pixels.
    let scale = monitors.first().map_or(1, |(m, _)| m.scale_factor()).max(1) as f64;
    let stride = grab.width as usize * 4;
    let surface = ImageSurface::create_for_data(grab.data, Format::Rgb24, grab.width as i32, grab.height as i32, stride as i32)
        .map_err(|e| CaptureError::Failed(e.to_string()))?;
    Ok(DesktopShot {
        surface,
        desktop: Rect::new(0.0, 0.0, f64::from(grab.width) / scale, f64::from(grab.height) / scale),
        pointer: grab.pointer.map(|(x, y)| Point::new(f64::from(x) / scale, f64::from(y) / scale)),
    })
}

// MARK: - Wayland

fn map_portal_error(error: ashpd::Error) -> CaptureError {
    match error {
        ashpd::Error::Response(_) => CaptureError::Denied,
        ashpd::Error::Portal(ashpd::PortalError::NotAllowed(_)) => CaptureError::Denied,
        ashpd::Error::Zbus(_) | ashpd::Error::Portal(ashpd::PortalError::ZBus(_)) => CaptureError::Unsupported(
            "The screenshot portal isn't available. Make sure xdg-desktop-portal and your desktop's portal \
             backend (for example xdg-desktop-portal-gnome) are installed and running."
                .into(),
        ),
        other => CaptureError::Failed(other.to_string()),
    }
}

async fn request_portal_screenshot() -> Result<PathBuf, CaptureError> {
    let response = ashpd::desktop::screenshot::Screenshot::request()
        .interactive(false)
        .modal(false)
        .send()
        .await
        .map_err(map_portal_error)?
        .response()
        .map_err(map_portal_error)?;
    response
        .uri()
        .to_file_path()
        .map_err(|()| CaptureError::Failed("The portal returned an unusable file location.".into()))
}

async fn capture_wayland(monitors: &[(gdk::Monitor, Rect)]) -> Result<DesktopShot, CaptureError> {
    let path = request_portal_screenshot().await?;
    let texture = gdk::Texture::from_filename(&path).map_err(|e| CaptureError::Failed(format!("Couldn't read the screenshot: {e}")));
    // The portal writes a regular file for every request; don't leave one behind.
    let _ = std::fs::remove_file(&path);
    let texture = texture?;

    let (width, height) = (texture.width(), texture.height());
    let stride = width as usize * 4;
    let mut data = vec![0u8; stride * height as usize];
    texture.download(&mut data, stride);
    let surface = ImageSurface::create_for_data(data, Format::ARgb32, width, height, stride as i32)
        .map_err(|e| CaptureError::Failed(e.to_string()))?;

    let rects: Vec<Rect> = monitors.iter().map(|(_, r)| *r).collect();
    let desktop = layout::union_rect(&rects).ok_or_else(|| CaptureError::Failed("No monitors found.".into()))?;
    Ok(DesktopShot { surface, desktop, pointer: None })
}

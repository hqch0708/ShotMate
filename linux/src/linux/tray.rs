//! StatusNotifierItem tray icon (shown by the AppIndicator extension on GNOME, natively on KDE).

use gtk4::prelude::*;
use gtk4::{gdk, glib};
use ksni::blocking::TrayMethods;
use ksni::menu::{MenuItem, StandardItem};

#[derive(Clone, Copy, Debug)]
pub enum TrayMessage {
    Capture,
    Settings,
    Quit,
}

const ICON_32: &[u8] = include_bytes!("../../data/icons/hicolor/32x32/apps/io.github.shimentosh.ShotMate.png");
const ICON_64: &[u8] = include_bytes!("../../data/icons/hicolor/64x64/apps/io.github.shimentosh.ShotMate.png");

struct ShotMateTray {
    sender: async_channel::Sender<TrayMessage>,
    icons: Vec<ksni::Icon>,
}

impl ShotMateTray {
    fn item(label: &str, icon: &str, message: TrayMessage) -> MenuItem<Self> {
        StandardItem {
            label: label.into(),
            icon_name: icon.into(),
            activate: Box::new(move |tray: &mut Self| {
                let _ = tray.sender.send_blocking(message);
            }),
            ..Default::default()
        }
        .into()
    }
}

impl ksni::Tray for ShotMateTray {
    fn id(&self) -> String {
        crate::linux::APP_ID.into()
    }

    fn title(&self) -> String {
        "ShotMate".into()
    }

    fn category(&self) -> ksni::Category {
        ksni::Category::ApplicationStatus
    }

    // Shipped as pixmaps so the icon shows even when the app isn't installed system-wide.
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icons.clone()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.sender.send_blocking(TrayMessage::Capture);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            Self::item("Capture Screenshot", "camera-photo-symbolic", TrayMessage::Capture),
            MenuItem::Separator,
            Self::item("Settings…", "preferences-system-symbolic", TrayMessage::Settings),
            MenuItem::Separator,
            Self::item("Quit ShotMate", "application-exit-symbolic", TrayMessage::Quit),
        ]
    }
}

/// Converts an embedded PNG into the ARGB32 (network byte order) format SNI expects.
fn icon_from_png(png: &'static [u8]) -> Option<ksni::Icon> {
    let texture = gdk::Texture::from_bytes(&glib::Bytes::from_static(png)).ok()?;
    let (width, height) = (texture.width(), texture.height());
    let stride = width as usize * 4;
    let mut bgra = vec![0u8; stride * height as usize];
    texture.download(&mut bgra, stride);

    let mut data = Vec::with_capacity(bgra.len());
    for px in bgra.chunks_exact(4) {
        let (b, g, r, a) = (px[0], px[1], px[2], px[3]);
        // GDK hands out premultiplied alpha; SNI wants straight alpha.
        let unpremultiply = |c: u8| if a == 0 { 0 } else { ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8 };
        data.extend_from_slice(&[a, unpremultiply(r), unpremultiply(g), unpremultiply(b)]);
    }
    Some(ksni::Icon { width, height, data })
}

/// Starts the tray on its own thread. If no StatusNotifierWatcher exists yet (early in the
/// session) the icon appears as soon as one shows up.
pub fn spawn(sender: async_channel::Sender<TrayMessage>) {
    let icons = [ICON_32, ICON_64].into_iter().filter_map(icon_from_png).collect();
    let tray = ShotMateTray { sender, icons };
    let spawned = std::thread::Builder::new().name("shotmate-tray".into()).spawn(move || {
        match tray.assume_sni_available(true).spawn() {
            Ok(_handle) => loop {
                // The service runs on its own thread; keep the handle alive.
                std::thread::park();
            },
            Err(error) => eprintln!("shotmate: tray icon unavailable: {error}"),
        }
    });
    if let Err(error) = spawned {
        eprintln!("shotmate: couldn't start the tray thread: {error}");
    }
}

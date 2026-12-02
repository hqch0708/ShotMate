//! Pure layout and coordinate math for the capture overlay: toolbar and badge placement,
//! mapping the selection onto image pixels, and cutting per-monitor images out of a
//! desktop-wide screenshot.

use crate::geometry::{Point, Rect, Size};

const TOOLBAR_MARGIN: f64 = 8.0;

/// Where to put the floating toolbar: below the selection, else above, else inside its
/// bottom edge; right-aligned with the selection and kept on screen.
pub fn toolbar_origin(selection: &Rect, toolbar: Size, bounds: &Rect) -> Point {
    let m = TOOLBAR_MARGIN;
    let y = if selection.max_y() + m + toolbar.height <= bounds.max_y() - m {
        selection.max_y() + m
    } else if selection.min_y() - m - toolbar.height >= bounds.min_y() + m {
        selection.min_y() - m - toolbar.height
    } else {
        selection.max_y() - m - toolbar.height
    };
    let x = (selection.max_x() - toolbar.width)
        .max(bounds.min_x() + m)
        .min(bounds.max_x() - toolbar.width - m);
    Point::new(x, y)
}

/// Where to put the "W × H" badge: above the selection's top-left corner, or inside it
/// when there's no room.
pub fn badge_origin(selection: &Rect, badge: Size, bounds: &Rect) -> Point {
    let mut x = selection.min_x();
    let mut y = selection.min_y() - badge.height - 6.0;
    if y < bounds.min_y() + 4.0 {
        y = selection.min_y() + 6.0;
        x = selection.min_x() + 6.0;
    }
    x = x.max(bounds.min_x() + 4.0).min(bounds.max_x() - badge.width - 4.0);
    Point::new(x, y)
}

pub fn size_badge_text(selection: &Rect) -> String {
    format!("{} × {}", selection.width as i64, selection.height as i64)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExportRegion {
    /// Pixels of the screen image to keep.
    pub pixels: PixelRect,
    /// Image pixels per view point.
    pub scale_x: f64,
    pub scale_y: f64,
}

impl ExportRegion {
    /// Size of the exported region in view points.
    pub fn point_size(&self) -> Size {
        Size::new(f64::from(self.pixels.width) / self.scale_x, f64::from(self.pixels.height) / self.scale_y)
    }
}

/// Maps a selection (view points) onto the screen image so the export is pixel-exact at the
/// display's native density.
pub fn export_region(selection: &Rect, view: Size, image_width: u32, image_height: u32) -> Option<ExportRegion> {
    if view.width <= 0.0 || view.height <= 0.0 {
        return None;
    }
    let scale_x = f64::from(image_width) / view.width;
    let scale_y = f64::from(image_height) / view.height;
    let wanted = Rect::new(
        selection.min_x() * scale_x,
        selection.min_y() * scale_y,
        selection.width * scale_x,
        selection.height * scale_y,
    )
    .integral();
    let image = Rect::new(0.0, 0.0, f64::from(image_width), f64::from(image_height));
    let pixels = wanted.intersection(&image).filter(|r| !r.is_empty())?;
    Some(ExportRegion {
        pixels: PixelRect {
            x: pixels.x as i32,
            y: pixels.y as i32,
            width: pixels.width as i32,
            height: pixels.height as i32,
        },
        scale_x,
        scale_y,
    })
}

/// Cuts one monitor out of a desktop-wide image. `monitor` and `desktop` are in logical
/// points; the image covers exactly `desktop`, so its pixel density is derived from them.
pub fn monitor_pixel_rect(monitor: &Rect, desktop: &Rect, image_width: u32, image_height: u32) -> Option<PixelRect> {
    if desktop.width <= 0.0 || desktop.height <= 0.0 {
        return None;
    }
    let sx = f64::from(image_width) / desktop.width;
    let sy = f64::from(image_height) / desktop.height;
    let x0 = ((monitor.min_x() - desktop.min_x()) * sx).round().max(0.0);
    let y0 = ((monitor.min_y() - desktop.min_y()) * sy).round().max(0.0);
    let x1 = ((monitor.max_x() - desktop.min_x()) * sx).round().min(f64::from(image_width));
    let y1 = ((monitor.max_y() - desktop.min_y()) * sy).round().min(f64::from(image_height));
    if x1 - x0 < 1.0 || y1 - y0 < 1.0 {
        return None;
    }
    Some(PixelRect { x: x0 as i32, y: y0 as i32, width: (x1 - x0) as i32, height: (y1 - y0) as i32 })
}

/// Bounding box of all monitor rects.
pub fn union_rect(rects: &[Rect]) -> Option<Rect> {
    let first = rects.first()?;
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (first.min_x(), first.min_y(), first.max_x(), first.max_y());
    for r in &rects[1..] {
        min_x = min_x.min(r.min_x());
        min_y = min_y.min(r.min_y());
        max_x = max_x.max(r.max_x());
        max_y = max_y.max(r.max_y());
    }
    Some(Rect::new(min_x, min_y, max_x - min_x, max_y - min_y))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionKind {
    X11,
    Wayland,
    Unknown,
}

/// Decides which display-server strategy to use from the environment. `XDG_SESSION_TYPE`
/// wins, since `DISPLAY` is also set under Wayland (XWayland).
pub fn detect_session(xdg_session_type: Option<&str>, wayland_display: Option<&str>, display: Option<&str>) -> SessionKind {
    let non_empty = |v: Option<&str>| v.is_some_and(|s| !s.is_empty());
    match xdg_session_type.map(str::to_ascii_lowercase).as_deref() {
        Some("wayland") => SessionKind::Wayland,
        Some("x11") => SessionKind::X11,
        _ if non_empty(wayland_display) => SessionKind::Wayland,
        _ if non_empty(display) => SessionKind::X11,
        _ => SessionKind::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: Rect = Rect::new(0.0, 0.0, 1000.0, 800.0);
    const TOOLBAR: Size = Size::new(400.0, 40.0);

    #[test]
    fn toolbar_goes_below_and_is_kept_inside_the_left_margin() {
        let sel = Rect::new(100.0, 100.0, 300.0, 200.0);
        assert_eq!(toolbar_origin(&sel, TOOLBAR, &BOUNDS), Point::new(8.0, 308.0));
    }

    #[test]
    fn toolbar_right_edge_aligns_with_selection_when_it_fits() {
        let sel = Rect::new(300.0, 100.0, 500.0, 200.0);
        assert_eq!(toolbar_origin(&sel, TOOLBAR, &BOUNDS), Point::new(400.0, 308.0));
    }

    #[test]
    fn toolbar_flips_above_then_inside() {
        let low = Rect::new(300.0, 500.0, 500.0, 290.0);
        assert_eq!(toolbar_origin(&low, TOOLBAR, &BOUNDS), Point::new(400.0, 500.0 - 8.0 - 40.0));
        let full = Rect::new(0.0, 0.0, 1000.0, 800.0);
        assert_eq!(toolbar_origin(&full, TOOLBAR, &BOUNDS), Point::new(592.0, 800.0 - 8.0 - 40.0));
    }

    #[test]
    fn toolbar_stays_on_screen_horizontally() {
        let narrow = Rect::new(980.0, 100.0, 20.0, 20.0);
        let p = toolbar_origin(&narrow, TOOLBAR, &BOUNDS);
        assert_eq!(p.x, 1000.0 - 400.0 - 8.0);
    }

    #[test]
    fn badge_sits_above_or_falls_inside() {
        let badge = Size::new(70.0, 20.0);
        assert_eq!(badge_origin(&Rect::new(100.0, 100.0, 50.0, 50.0), badge, &BOUNDS), Point::new(100.0, 74.0));
        assert_eq!(badge_origin(&Rect::new(100.0, 10.0, 50.0, 50.0), badge, &BOUNDS), Point::new(106.0, 16.0));
        assert_eq!(badge_origin(&Rect::new(990.0, 100.0, 10.0, 50.0), badge, &BOUNDS).x, 1000.0 - 70.0 - 4.0);
        assert_eq!(size_badge_text(&Rect::new(0.0, 0.0, 640.0, 480.0)), "640 × 480");
    }

    #[test]
    fn export_region_at_retina_density() {
        let r = export_region(&Rect::new(10.0, 20.0, 100.0, 50.0), Size::new(500.0, 400.0), 1000, 800).unwrap();
        assert_eq!(r.pixels, PixelRect { x: 20, y: 40, width: 200, height: 100 });
        assert_eq!((r.scale_x, r.scale_y), (2.0, 2.0));
        assert_eq!(r.point_size(), Size::new(100.0, 50.0));
    }

    #[test]
    fn export_region_handles_fractional_scale_and_rejects_empty() {
        let r = export_region(&Rect::new(1.0, 1.0, 3.0, 3.0), Size::new(100.0, 100.0), 150, 150).unwrap();
        assert_eq!(r.pixels, PixelRect { x: 1, y: 1, width: 5, height: 5 });
        assert!(export_region(&Rect::new(0.0, 0.0, 0.0, 10.0), Size::new(100.0, 100.0), 100, 100).is_none());
        assert!(export_region(&Rect::new(0.0, 0.0, 10.0, 10.0), Size::new(0.0, 0.0), 100, 100).is_none());
    }

    #[test]
    fn monitors_are_cut_from_the_desktop_image() {
        let left = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        let right = Rect::new(1920.0, 0.0, 1280.0, 1024.0);
        let desktop = union_rect(&[left, right]).unwrap();
        assert_eq!(desktop, Rect::new(0.0, 0.0, 3200.0, 1080.0));
        // Image captured at 2x.
        assert_eq!(monitor_pixel_rect(&left, &desktop, 6400, 2160), Some(PixelRect { x: 0, y: 0, width: 3840, height: 2160 }));
        assert_eq!(
            monitor_pixel_rect(&right, &desktop, 6400, 2160),
            Some(PixelRect { x: 3840, y: 0, width: 2560, height: 2048 })
        );
    }

    #[test]
    fn monitor_rect_respects_negative_origins_and_clamps() {
        let a = Rect::new(-1280.0, 100.0, 1280.0, 720.0);
        let b = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        let desktop = union_rect(&[a, b]).unwrap();
        assert_eq!(desktop, Rect::new(-1280.0, 0.0, 3200.0, 1080.0));
        assert_eq!(monitor_pixel_rect(&a, &desktop, 3200, 1080), Some(PixelRect { x: 0, y: 100, width: 1280, height: 720 }));
        let outside = Rect::new(5000.0, 0.0, 100.0, 100.0);
        assert_eq!(monitor_pixel_rect(&outside, &desktop, 3200, 1080), None);
        assert_eq!(union_rect(&[]), None);
    }

    #[test]
    fn session_detection_prefers_xdg_session_type() {
        assert_eq!(detect_session(Some("wayland"), Some("wayland-0"), Some(":0")), SessionKind::Wayland);
        assert_eq!(detect_session(Some("x11"), Some("wayland-0"), Some(":0")), SessionKind::X11);
        assert_eq!(detect_session(None, Some("wayland-0"), Some(":0")), SessionKind::Wayland);
        assert_eq!(detect_session(Some("tty"), None, Some(":0")), SessionKind::X11);
        assert_eq!(detect_session(None, Some(""), None), SessionKind::Unknown);
    }
}

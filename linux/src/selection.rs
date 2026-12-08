//! Geometry for the capture selection: creating, moving, resizing and hit-testing.
//! Mirrors `SelectionManager.swift`: rects are in the overlay's top-left-origin point
//! coordinates and snapped to whole points.

use crate::geometry::{Point, Rect, Size};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionHandle {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl SelectionHandle {
    pub const ALL: [SelectionHandle; 8] = [
        Self::TopLeft,
        Self::Top,
        Self::TopRight,
        Self::Right,
        Self::BottomRight,
        Self::Bottom,
        Self::BottomLeft,
        Self::Left,
    ];

    pub fn point(self, rect: &Rect) -> Point {
        match self {
            Self::TopLeft => Point::new(rect.min_x(), rect.min_y()),
            Self::Top => Point::new(rect.mid_x(), rect.min_y()),
            Self::TopRight => Point::new(rect.max_x(), rect.min_y()),
            Self::Right => Point::new(rect.max_x(), rect.mid_y()),
            Self::BottomRight => Point::new(rect.max_x(), rect.max_y()),
            Self::Bottom => Point::new(rect.mid_x(), rect.max_y()),
            Self::BottomLeft => Point::new(rect.min_x(), rect.max_y()),
            Self::Left => Point::new(rect.min_x(), rect.mid_y()),
        }
    }

    pub fn is_corner(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopRight | Self::BottomRight | Self::BottomLeft)
    }

    /// CSS cursor name for resizing with this handle.
    pub fn cursor_name(self) -> &'static str {
        match self {
            Self::TopLeft => "nw-resize",
            Self::Top => "n-resize",
            Self::TopRight => "ne-resize",
            Self::Right => "e-resize",
            Self::BottomRight => "se-resize",
            Self::Bottom => "s-resize",
            Self::BottomLeft => "sw-resize",
            Self::Left => "w-resize",
        }
    }
}

/// Handles worth drawing: edge handles are hidden on small selections.
pub fn visible_handles(rect: &Rect) -> Vec<SelectionHandle> {
    let small = rect.width < 40.0 || rect.height < 40.0;
    SelectionHandle::ALL
        .into_iter()
        .filter(|h| h.is_corner() || !small)
        .collect()
}

#[derive(Clone, Debug)]
pub struct SelectionManager {
    bounds: Rect,
    rect: Option<Rect>,
}

impl SelectionManager {
    pub const MINIMUM_SIZE: f64 = 4.0;
    const HANDLE_HIT_RADIUS: f64 = 12.0;
    const EDGE_HIT_TOLERANCE: f64 = 6.0;

    pub fn new(bounds: Rect) -> Self {
        Self { bounds, rect: None }
    }

    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    pub fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
        self.rect = self.rect.map(|r| self.normalized(&r));
    }

    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    pub fn set(&mut self, rect: Option<Rect>) {
        self.rect = rect.map(|r| self.normalized(&r));
    }

    pub fn clear(&mut self) {
        self.rect = None;
    }

    pub fn rect_from(&self, anchor: Point, point: Point) -> Rect {
        self.normalized(&Rect::from_corners(anchor, point))
    }

    pub fn clamp_point(&self, p: Point) -> Point {
        Point::new(
            p.x.max(self.bounds.min_x()).min(self.bounds.max_x()),
            p.y.max(self.bounds.min_y()).min(self.bounds.max_y()),
        )
    }

    pub fn handle_at(&self, point: Point) -> Option<SelectionHandle> {
        let rect = self.rect?;
        // Corners win over edge midpoints where they overlap on tiny selections.
        let ordered = SelectionHandle::ALL
            .into_iter()
            .filter(|h| h.is_corner())
            .chain(SelectionHandle::ALL.into_iter().filter(|h| !h.is_corner()));
        for handle in ordered {
            if handle.point(&rect).distance(point) <= Self::HANDLE_HIT_RADIUS {
                return Some(handle);
            }
        }

        // The whole edge is draggable, not just the handle in its middle.
        let t = Self::EDGE_HIT_TOLERANCE;
        let within_x = point.x >= rect.min_x() - t && point.x <= rect.max_x() + t;
        let within_y = point.y >= rect.min_y() - t && point.y <= rect.max_y() + t;
        if within_y && (point.x - rect.min_x()).abs() <= t {
            return Some(SelectionHandle::Left);
        }
        if within_y && (point.x - rect.max_x()).abs() <= t {
            return Some(SelectionHandle::Right);
        }
        if within_x && (point.y - rect.min_y()).abs() <= t {
            return Some(SelectionHandle::Top);
        }
        if within_x && (point.y - rect.max_y()).abs() <= t {
            return Some(SelectionHandle::Bottom);
        }
        None
    }

    pub fn moved(&self, start: &Rect, delta: Size) -> Rect {
        let mut moved = start.offset_by(delta.width, delta.height);
        moved.x = moved.x.max(self.bounds.min_x()).min(self.bounds.max_x() - moved.width);
        moved.y = moved.y.max(self.bounds.min_y()).min(self.bounds.max_y() - moved.height);
        moved
    }

    pub fn resized(&self, start: &Rect, handle: SelectionHandle, delta: Size) -> Rect {
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (start.min_x(), start.max_x(), start.min_y(), start.max_y());
        let (dx, dy) = (delta.width, delta.height);
        match handle {
            SelectionHandle::TopLeft => {
                min_x += dx;
                min_y += dy;
            }
            SelectionHandle::Top => min_y += dy,
            SelectionHandle::TopRight => {
                max_x += dx;
                min_y += dy;
            }
            SelectionHandle::Right => max_x += dx,
            SelectionHandle::BottomRight => {
                max_x += dx;
                max_y += dy;
            }
            SelectionHandle::Bottom => max_y += dy,
            SelectionHandle::BottomLeft => {
                min_x += dx;
                max_y += dy;
            }
            SelectionHandle::Left => min_x += dx,
        }
        // Dragging past the opposite edge flips the selection instead of collapsing it.
        self.normalized(&Rect::new(
            min_x.min(max_x),
            min_y.min(max_y),
            (max_x - min_x).abs(),
            (max_y - min_y).abs(),
        ))
    }

    fn normalized(&self, rect: &Rect) -> Rect {
        let Some(clamped) = rect.standardized().intersection(&self.bounds) else {
            return Rect::ZERO;
        };
        let (min_x, min_y) = (clamped.min_x().round(), clamped.min_y().round());
        let (max_x, max_y) = (clamped.max_x().round(), clamped.max_y().round());
        Rect::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manager() -> SelectionManager {
        SelectionManager::new(Rect::new(0.0, 0.0, 800.0, 600.0))
    }

    #[test]
    fn rect_from_snaps_to_whole_points_and_clamps() {
        let m = manager();
        let r = m.rect_from(Point::new(10.4, 20.6), Point::new(900.2, 100.4));
        assert_eq!(r, Rect::new(10.0, 21.0, 790.0, 79.0));
    }

    #[test]
    fn rect_from_works_in_any_drag_direction() {
        let m = manager();
        let r = m.rect_from(Point::new(100.0, 100.0), Point::new(40.0, 30.0));
        assert_eq!(r, Rect::new(40.0, 30.0, 60.0, 70.0));
    }

    #[test]
    fn rect_entirely_outside_bounds_collapses_to_zero() {
        let m = manager();
        assert_eq!(m.rect_from(Point::new(900.0, 700.0), Point::new(950.0, 750.0)), Rect::ZERO);
    }

    #[test]
    fn handle_hit_testing_prefers_corners_and_covers_whole_edges() {
        let mut m = manager();
        m.set(Some(Rect::new(100.0, 100.0, 200.0, 100.0)));
        assert_eq!(m.handle_at(Point::new(104.0, 103.0)), Some(SelectionHandle::TopLeft));
        assert_eq!(m.handle_at(Point::new(200.0, 100.0)), Some(SelectionHandle::Top));
        // Far from any handle but inside the edge tolerance.
        assert_eq!(m.handle_at(Point::new(300.0, 130.0)), Some(SelectionHandle::Right));
        assert_eq!(m.handle_at(Point::new(150.0, 203.0)), Some(SelectionHandle::Bottom));
        assert_eq!(m.handle_at(Point::new(98.0, 120.0)), Some(SelectionHandle::Left));
        assert_eq!(m.handle_at(Point::new(200.0, 150.0)), None);
        assert_eq!(m.handle_at(Point::new(50.0, 150.0)), None);
    }

    #[test]
    fn corner_beats_edge_handle_on_tiny_selection() {
        let mut m = manager();
        m.set(Some(Rect::new(100.0, 100.0, 10.0, 10.0)));
        assert_eq!(m.handle_at(Point::new(105.0, 100.0)), Some(SelectionHandle::TopLeft));
    }

    #[test]
    fn moving_is_clamped_to_bounds() {
        let m = manager();
        let start = Rect::new(700.0, 500.0, 80.0, 60.0);
        assert_eq!(m.moved(&start, Size::new(100.0, 100.0)), Rect::new(720.0, 540.0, 80.0, 60.0));
        assert_eq!(m.moved(&start, Size::new(-1000.0, -1000.0)), Rect::new(0.0, 0.0, 80.0, 60.0));
    }

    #[test]
    fn resizing_past_the_opposite_edge_flips() {
        let m = manager();
        let start = Rect::new(100.0, 100.0, 100.0, 100.0);
        let r = m.resized(&start, SelectionHandle::Right, Size::new(-150.0, 0.0));
        assert_eq!(r, Rect::new(50.0, 100.0, 50.0, 100.0));
        let r = m.resized(&start, SelectionHandle::TopLeft, Size::new(150.0, 150.0));
        assert_eq!(r, Rect::new(200.0, 200.0, 50.0, 50.0));
    }

    #[test]
    fn resizing_edge_handle_keeps_other_axis() {
        let m = manager();
        let start = Rect::new(100.0, 100.0, 100.0, 100.0);
        assert_eq!(m.resized(&start, SelectionHandle::Bottom, Size::new(40.0, 25.0)), Rect::new(100.0, 100.0, 100.0, 125.0));
    }

    #[test]
    fn small_selections_hide_edge_handles() {
        assert_eq!(visible_handles(&Rect::new(0.0, 0.0, 30.0, 100.0)).len(), 4);
        assert_eq!(visible_handles(&Rect::new(0.0, 0.0, 100.0, 100.0)).len(), 8);
    }

    #[test]
    fn set_bounds_reclamps_selection() {
        let mut m = manager();
        m.set(Some(Rect::new(700.0, 500.0, 100.0, 100.0)));
        m.set_bounds(Rect::new(0.0, 0.0, 750.0, 550.0));
        assert_eq!(m.rect(), Some(Rect::new(700.0, 500.0, 50.0, 50.0)));
    }
}

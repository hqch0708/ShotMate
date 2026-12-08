//! Annotation data model and the math behind each shape. Rendering lives in the UI
//! crate (cairo); everything here is plain data so it can be tested anywhere.
//!
//! Annotations live in the overlay's coordinate space (points, top-left origin), so the
//! same drawing code renders both the live preview and the full-resolution export.

use crate::geometry::{Point, Rect, Size};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnnotationColor {
    Red,
    Yellow,
    Green,
    Blue,
    Black,
    White,
}

impl AnnotationColor {
    pub const ALL: [AnnotationColor; 6] = [Self::Red, Self::Yellow, Self::Green, Self::Blue, Self::Black, Self::White];

    pub fn rgb8(self) -> (u8, u8, u8) {
        match self {
            Self::Red => (255, 59, 48),
            Self::Yellow => (255, 204, 0),
            Self::Green => (51, 199, 89),
            Self::Blue => (10, 132, 255),
            Self::Black => (26, 26, 26),
            Self::White => (255, 255, 255),
        }
    }

    /// Components in 0...1.
    pub fn rgb(self) -> (f64, f64, f64) {
        let (r, g, b) = self.rgb8();
        (f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Black => "black",
            Self::White => "white",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Red => "Red",
            Self::Yellow => "Yellow",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::Black => "Black",
            Self::White => "White",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineWeight {
    Thin,
    Medium,
    Thick,
}

impl LineWeight {
    pub fn line_width(self) -> f64 {
        match self {
            Self::Thin => 2.0,
            Self::Medium => 4.0,
            Self::Thick => 7.0,
        }
    }

    pub fn font_size(self) -> f64 {
        match self {
            Self::Thin => 16.0,
            Self::Medium => 22.0,
            Self::Thick => 30.0,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Thin => "Thin",
            Self::Medium => "Medium",
            Self::Thick => "Thick",
        }
    }

    /// Cycles thin → medium → thick → thin.
    pub fn next(self) -> LineWeight {
        match self {
            Self::Thin => Self::Medium,
            Self::Medium => Self::Thick,
            Self::Thick => Self::Thin,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnnotationTool {
    Pen,
    Arrow,
    Rectangle,
    Text,
}

impl AnnotationTool {
    pub const ALL: [AnnotationTool; 4] = [Self::Pen, Self::Arrow, Self::Rectangle, Self::Text];

    pub fn title(self) -> &'static str {
        match self {
            Self::Pen => "Pen",
            Self::Arrow => "Arrow",
            Self::Rectangle => "Rectangle",
            Self::Text => "Text",
        }
    }

    /// Single-key shortcut inside capture mode.
    pub fn key(self) -> char {
        match self {
            Self::Pen => 'p',
            Self::Arrow => 'a',
            Self::Rectangle => 'r',
            Self::Text => 't',
        }
    }

    pub fn from_key(key: char) -> Option<AnnotationTool> {
        let key = key.to_ascii_lowercase();
        Self::ALL.into_iter().find(|t| t.key() == key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnnotationStyle {
    pub color: AnnotationColor,
    pub line_width: f64,
    pub font_size: f64,
}

impl AnnotationStyle {
    pub fn new(color: AnnotationColor, weight: LineWeight) -> Self {
        Self { color, line_width: weight.line_width(), font_size: weight.font_size() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Annotation {
    Pen { points: Vec<Point>, style: AnnotationStyle },
    Arrow { start: Point, end: Point, style: AnnotationStyle },
    Rectangle { start: Point, end: Point, style: AnnotationStyle },
    /// A single line of text; `origin` is the top-left corner of its line box.
    Text { text: String, origin: Point, style: AnnotationStyle },
}

impl Annotation {
    /// Annotations that are too small to be intentional (a stray click) are discarded.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Pen { points, .. } => points.is_empty(),
            Self::Arrow { start, end, .. } => start.distance(*end) < 4.0,
            Self::Rectangle { start, end, .. } => {
                let r = Rect::from_corners(*start, *end);
                r.width < 3.0 && r.height < 3.0
            }
            Self::Text { text, .. } => text.trim().is_empty(),
        }
    }

    pub fn style(&self) -> &AnnotationStyle {
        match self {
            Self::Pen { style, .. } | Self::Arrow { style, .. } | Self::Rectangle { style, .. } | Self::Text { style, .. } => style,
        }
    }
}

/// How far from a mark a click still counts as touching it.
pub const HIT_TOLERANCE: f64 = 8.0;
/// Hit radius of the dots shown on a selected mark.
pub const HANDLE_HIT_RADIUS: f64 = 10.0;

fn distance_to_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length_squared = dx * dx + dy * dy;
    if length_squared == 0.0 {
        return p.distance(a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / length_squared).clamp(0.0, 1.0);
    p.distance(Point::new(a.x + t * dx, a.y + t * dy))
}

fn offset(p: Point, delta: Size) -> Point {
    Point::new(p.x + delta.width, p.y + delta.height)
}

fn inset(rect: &Rect, d: f64) -> Rect {
    Rect::new(rect.x + d, rect.y + d, rect.width - 2.0 * d, rect.height - 2.0 * d)
}

fn contains_rect(rect: &Rect, p: Point) -> bool {
    rect.width > 0.0 && rect.height > 0.0 && rect.contains(p)
}

impl Annotation {
    /// Approximate box of a text mark; the real glyph metrics live in the UI crate.
    fn text_bounds(text: &str, origin: Point, style: &AnnotationStyle) -> Rect {
        Rect::new(origin.x, origin.y, text.chars().count() as f64 * style.font_size * 0.6, style.font_size * 1.25)
    }

    /// Points the user can drag to reshape the mark (empty when it can only be moved).
    pub fn handles(&self) -> Vec<Point> {
        match self {
            Self::Arrow { start, end, .. } => vec![*start, *end],
            Self::Rectangle { start, end, .. } => {
                let r = Rect::from_corners(*start, *end);
                vec![
                    Point::new(r.min_x(), r.min_y()),
                    Point::new(r.max_x(), r.min_y()),
                    Point::new(r.max_x(), r.max_y()),
                    Point::new(r.min_x(), r.max_y()),
                ]
            }
            _ => Vec::new(),
        }
    }

    /// Point that drags the whole mark around.
    pub fn move_handle(&self) -> Option<Point> {
        match self {
            Self::Pen { points, .. } => points.get(points.len() / 2).copied(),
            Self::Arrow { start, end, .. } => Some(Point::new((start.x + end.x) / 2.0, (start.y + end.y) / 2.0)),
            Self::Rectangle { start, end, .. } => {
                let r = Rect::from_corners(*start, *end);
                Some(Point::new(r.mid_x(), r.min_y()))
            }
            Self::Text { .. } => None,
        }
    }

    pub fn hit(&self, p: Point, tolerance: f64) -> bool {
        match self {
            Self::Pen { points, style } => {
                let reach = tolerance + style.line_width / 2.0;
                match points.as_slice() {
                    [] => false,
                    [only] => only.distance(p) <= reach,
                    _ => points.windows(2).any(|w| distance_to_segment(p, w[0], w[1]) <= reach),
                }
            }
            Self::Arrow { start, end, style } => distance_to_segment(p, *start, *end) <= tolerance + style.line_width.max(8.0) / 2.0,
            Self::Rectangle { start, end, style } => {
                let r = Rect::from_corners(*start, *end);
                let reach = tolerance + style.line_width / 2.0;
                contains_rect(&inset(&r, -reach), p) && !contains_rect(&inset(&r, reach), p)
            }
            Self::Text { text, origin, style } => {
                contains_rect(&inset(&Self::text_bounds(text, *origin, style), -tolerance), p)
            }
        }
    }

    pub fn translated(&self, delta: Size) -> Annotation {
        match self {
            Self::Pen { points, style } => Self::Pen { points: points.iter().map(|&p| offset(p, delta)).collect(), style: *style },
            Self::Arrow { start, end, style } => Self::Arrow { start: offset(*start, delta), end: offset(*end, delta), style: *style },
            Self::Rectangle { start, end, style } => {
                Self::Rectangle { start: offset(*start, delta), end: offset(*end, delta), style: *style }
            }
            Self::Text { text, origin, style } => Self::Text { text: text.clone(), origin: offset(*origin, delta), style: *style },
        }
    }

    /// Dragging a rectangle corner keeps the opposite corner fixed.
    pub fn with_handle_moved(&self, index: usize, to: Point) -> Annotation {
        match self {
            Self::Arrow { start, end, style } => {
                if index == 0 {
                    Self::Arrow { start: to, end: *end, style: *style }
                } else {
                    Self::Arrow { start: *start, end: to, style: *style }
                }
            }
            Self::Rectangle { style, .. } => {
                let handles = self.handles();
                Self::Rectangle { start: handles[(index + 2) % 4], end: to, style: *style }
            }
            _ => self.clone(),
        }
    }
}

/// Minimum distance between successive pen samples.
pub const PEN_MIN_DISTANCE: f64 = 0.75;

fn pen_add(points: &mut Vec<Point>, point: Point) {
    if let Some(last) = points.last() {
        if last.distance(point) >= PEN_MIN_DISTANCE {
            points.push(point);
        }
    }
}

/// How to stroke a freehand line: quadratic curves through segment midpoints.
#[derive(Clone, Debug, PartialEq)]
pub enum PenPath {
    /// A single click: a filled dot of this diameter.
    Dot { center: Point, diameter: f64 },
    Curve { start: Point, quads: Vec<(Point, Point)>, end: Point },
}

pub fn pen_path(points: &[Point], line_width: f64) -> Option<PenPath> {
    let first = *points.first()?;
    if points.len() == 1 {
        return Some(PenPath::Dot { center: first, diameter: line_width });
    }
    let quads = points
        .windows(2)
        .map(|w| (w[0], Point::new((w[0].x + w[1].x) / 2.0, (w[0].y + w[1].y) / 2.0)))
        .collect();
    Some(PenPath::Curve { start: first, quads, end: points[points.len() - 1] })
}

/// Straight arrow with a solid head that scales with the line weight.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrowGeometry {
    pub start: Point,
    pub shaft_end: Point,
    /// Whether the shaft is long enough to be drawn at all (otherwise only the head shows).
    pub draws_shaft: bool,
    /// Tip, left corner, right corner.
    pub head: [Point; 3],
    pub shaft_width: f64,
    pub head_stroke_width: f64,
}

pub fn arrow_geometry(start: Point, end: Point, line_width: f64) -> Option<ArrowGeometry> {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let length = dx.hypot(dy);
    if length <= 1.0 {
        return None;
    }
    let (ux, uy) = (dx / length, dy / length);
    let head_length = (line_width * 3.5 + 6.0).max(12.0).min(length);
    let head_half_width = head_length * 0.55;

    let base = Point::new(end.x - ux * head_length, end.y - uy * head_length);
    let left = Point::new(base.x + uy * head_half_width, base.y - ux * head_half_width);
    let right = Point::new(base.x - uy * head_half_width, base.y + ux * head_half_width);
    // End the shaft inside the head so the round cap never pokes out of the tip.
    let shaft_end = Point::new(end.x - ux * head_length * 0.6, end.y - uy * head_length * 0.6);

    Some(ArrowGeometry {
        start,
        shaft_end,
        draws_shaft: length > head_length,
        head: [end, left, right],
        shaft_width: line_width,
        head_stroke_width: (line_width * 0.5).max(1.0),
    })
}

/// Corner radius of a rectangle outline.
pub fn rectangle_radius(rect: &Rect, line_width: f64) -> f64 {
    line_width.min(rect.width / 2.0).min(rect.height / 2.0)
}

pub fn rectangle_rect(start: Point, end: Point) -> Rect {
    Rect::from_corners(start, end)
}

/// The set of marks on one screen plus the one being dragged out.
#[derive(Clone, Debug, Default)]
pub struct AnnotationCanvas {
    annotations: Vec<Annotation>,
    in_progress: Option<Annotation>,
    selected: Option<usize>,
}

impl AnnotationCanvas {
    pub fn annotations(&self) -> &[Annotation] {
        &self.annotations
    }

    pub fn in_progress(&self) -> Option<&Annotation> {
        self.in_progress.as_ref()
    }

    pub fn has_annotations(&self) -> bool {
        !self.annotations.is_empty()
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn select(&mut self, index: Option<usize>) {
        self.selected = index.filter(|&i| i < self.annotations.len());
    }

    /// Topmost mark within reach of `point`.
    pub fn hit_annotation(&self, point: Point) -> Option<usize> {
        (0..self.annotations.len()).rev().find(|&i| self.annotations[i].hit(point, HIT_TOLERANCE))
    }

    /// Index of the reshape dot of the selected mark under `point`.
    pub fn handle_at(&self, point: Point) -> Option<usize> {
        let annotation = self.annotations.get(self.selected?)?;
        annotation.handles().iter().position(|h| h.distance(point) <= HANDLE_HIT_RADIUS)
    }

    pub fn is_on_move_handle(&self, point: Point) -> bool {
        self.selected
            .and_then(|i| self.annotations.get(i))
            .and_then(Annotation::move_handle)
            .is_some_and(|h| h.distance(point) <= HANDLE_HIT_RADIUS)
    }

    pub fn replace(&mut self, index: usize, annotation: Annotation) {
        if let Some(slot) = self.annotations.get_mut(index) {
            *slot = annotation;
        }
    }

    pub fn delete_selected(&mut self) -> bool {
        match self.selected.take() {
            Some(i) if i < self.annotations.len() => {
                self.annotations.remove(i);
                true
            }
            _ => false,
        }
    }

    pub fn begin(&mut self, tool: AnnotationTool, at: Point, style: AnnotationStyle) {
        self.selected = None;
        self.in_progress = match tool {
            AnnotationTool::Pen => Some(Annotation::Pen { points: vec![at], style }),
            AnnotationTool::Arrow => Some(Annotation::Arrow { start: at, end: at, style }),
            AnnotationTool::Rectangle => Some(Annotation::Rectangle { start: at, end: at, style }),
            AnnotationTool::Text => None,
        };
    }

    pub fn update(&mut self, to: Point) {
        match &mut self.in_progress {
            Some(Annotation::Pen { points, .. }) => pen_add(points, to),
            Some(Annotation::Arrow { end, .. }) | Some(Annotation::Rectangle { end, .. }) => *end = to,
            _ => {}
        }
    }

    pub fn end(&mut self) {
        if let Some(annotation) = self.in_progress.take() {
            if !annotation.is_empty() {
                self.annotations.push(annotation);
                self.selected = Some(self.annotations.len() - 1);
            }
        }
    }

    pub fn add(&mut self, annotation: Annotation) {
        if !annotation.is_empty() {
            self.annotations.push(annotation);
            self.selected = Some(self.annotations.len() - 1);
        }
    }

    pub fn undo(&mut self) -> bool {
        self.selected = None;
        self.annotations.pop().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> AnnotationStyle {
        AnnotationStyle::new(AnnotationColor::Red, LineWeight::Medium)
    }

    #[test]
    fn weights_cycle_and_scale() {
        assert_eq!(LineWeight::Thin.next(), LineWeight::Medium);
        assert_eq!(LineWeight::Thick.next(), LineWeight::Thin);
        assert_eq!(
            [LineWeight::Thin, LineWeight::Medium, LineWeight::Thick].map(|w| (w.line_width(), w.font_size())),
            [(2.0, 16.0), (4.0, 22.0), (7.0, 30.0)]
        );
    }

    #[test]
    fn tool_keys_round_trip() {
        for tool in AnnotationTool::ALL {
            assert_eq!(AnnotationTool::from_key(tool.key()), Some(tool));
        }
        assert_eq!(AnnotationTool::from_key('P'), Some(AnnotationTool::Pen));
        assert_eq!(AnnotationTool::from_key('x'), None);
    }

    #[test]
    fn color_palette_matches_spec() {
        assert_eq!(AnnotationColor::Red.rgb8(), (255, 59, 48));
        assert_eq!(AnnotationColor::Blue.rgb8(), (10, 132, 255));
        assert_eq!(AnnotationColor::White.rgb(), (1.0, 1.0, 1.0));
    }

    #[test]
    fn emptiness_rules() {
        let p = Point::new;
        assert!(Annotation::Arrow { start: p(0.0, 0.0), end: p(2.0, 2.0), style: style() }.is_empty());
        assert!(!Annotation::Arrow { start: p(0.0, 0.0), end: p(4.0, 0.0), style: style() }.is_empty());
        assert!(Annotation::Rectangle { start: p(0.0, 0.0), end: p(2.9, 2.9), style: style() }.is_empty());
        // A thin but long rectangle is a line, not a stray click.
        assert!(!Annotation::Rectangle { start: p(0.0, 0.0), end: p(2.0, 50.0), style: style() }.is_empty());
        assert!(Annotation::Text { text: " \t".into(), origin: p(0.0, 0.0), style: style() }.is_empty());
        assert!(!Annotation::Text { text: "hi".into(), origin: p(0.0, 0.0), style: style() }.is_empty());
        assert!(!Annotation::Pen { points: vec![p(1.0, 1.0)], style: style() }.is_empty());
    }

    #[test]
    fn arrow_head_scales_with_weight_and_is_capped_by_length() {
        let g = arrow_geometry(Point::new(0.0, 0.0), Point::new(100.0, 0.0), 4.0).unwrap();
        // head length = 4 * 3.5 + 6 = 20
        assert!(g.draws_shaft);
        assert_eq!(g.head[0], Point::new(100.0, 0.0));
        assert!((g.head[1].x - 80.0).abs() < 1e-9 && (g.head[1].y + 11.0).abs() < 1e-9);
        assert!((g.head[2].x - 80.0).abs() < 1e-9 && (g.head[2].y - 11.0).abs() < 1e-9);
        assert!((g.shaft_end.x - 88.0).abs() < 1e-9);
        assert_eq!(g.head_stroke_width, 2.0);

        let short = arrow_geometry(Point::new(0.0, 0.0), Point::new(10.0, 0.0), 4.0).unwrap();
        assert!(!short.draws_shaft);
        assert!((short.head[1].x - 0.0).abs() < 1e-9);
    }

    #[test]
    fn arrow_head_has_minimum_size_and_stroke() {
        let g = arrow_geometry(Point::new(0.0, 0.0), Point::new(0.0, 100.0), 1.0).unwrap();
        // 1 * 3.5 + 6 = 9.5, raised to 12.
        assert!((g.head[1].y - 88.0).abs() < 1e-9);
        assert_eq!(g.head_stroke_width, 1.0);
        assert!(arrow_geometry(Point::new(0.0, 0.0), Point::new(0.5, 0.5), 4.0).is_none());
    }

    #[test]
    fn pen_path_smooths_through_midpoints() {
        assert_eq!(pen_path(&[], 4.0), None);
        assert_eq!(pen_path(&[Point::new(5.0, 5.0)], 4.0), Some(PenPath::Dot { center: Point::new(5.0, 5.0), diameter: 4.0 }));
        let path = pen_path(&[Point::new(0.0, 0.0), Point::new(10.0, 0.0), Point::new(10.0, 10.0)], 4.0).unwrap();
        assert_eq!(
            path,
            PenPath::Curve {
                start: Point::new(0.0, 0.0),
                quads: vec![
                    (Point::new(0.0, 0.0), Point::new(5.0, 0.0)),
                    (Point::new(10.0, 0.0), Point::new(10.0, 5.0)),
                ],
                end: Point::new(10.0, 10.0),
            }
        );
    }

    #[test]
    fn rectangle_radius_is_bounded_by_size() {
        assert_eq!(rectangle_radius(&Rect::new(0.0, 0.0, 100.0, 100.0), 4.0), 4.0);
        assert_eq!(rectangle_radius(&Rect::new(0.0, 0.0, 100.0, 3.0), 4.0), 1.5);
    }

    #[test]
    fn canvas_pen_ignores_tiny_moves_and_discards_nothing_for_a_dot() {
        let mut canvas = AnnotationCanvas::default();
        canvas.begin(AnnotationTool::Pen, Point::new(0.0, 0.0), style());
        canvas.update(Point::new(0.5, 0.0));
        canvas.update(Point::new(1.0, 0.0));
        canvas.end();
        match &canvas.annotations()[0] {
            Annotation::Pen { points, .. } => assert_eq!(points.len(), 2),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn canvas_drops_stray_clicks_and_supports_undo() {
        let mut canvas = AnnotationCanvas::default();
        canvas.begin(AnnotationTool::Arrow, Point::new(0.0, 0.0), style());
        canvas.update(Point::new(1.0, 1.0));
        canvas.end();
        assert!(!canvas.has_annotations());

        canvas.begin(AnnotationTool::Rectangle, Point::new(0.0, 0.0), style());
        canvas.update(Point::new(30.0, 20.0));
        assert!(canvas.in_progress().is_some());
        canvas.end();
        canvas.add(Annotation::Text { text: String::new(), origin: Point::new(0.0, 0.0), style: style() });
        assert_eq!(canvas.annotations().len(), 1);
        assert!(canvas.undo());
        assert!(!canvas.undo());
    }

    #[test]
    fn rectangle_is_hit_on_its_stroke_only_and_reshapes_from_a_corner() {
        let rect = Annotation::Rectangle { start: Point::new(10.0, 10.0), end: Point::new(110.0, 60.0), style: style() };
        assert!(rect.hit(Point::new(60.0, 14.0), HIT_TOLERANCE));
        assert!(rect.hit(Point::new(10.0, 40.0), HIT_TOLERANCE));
        assert!(!rect.hit(Point::new(60.0, 35.0), HIT_TOLERANCE));
        assert!(!rect.hit(Point::new(200.0, 35.0), HIT_TOLERANCE));
        assert_eq!(rect.move_handle(), Some(Point::new(60.0, 10.0)));

        // Dragging the bottom-right corner keeps the top-left one fixed.
        let Annotation::Rectangle { start, end, .. } = rect.with_handle_moved(2, Point::new(150.0, 90.0)) else { panic!() };
        assert_eq!((start, end), (Point::new(10.0, 10.0), Point::new(150.0, 90.0)));
    }

    #[test]
    fn arrow_and_pen_move_and_hit_along_their_path() {
        let arrow = Annotation::Arrow { start: Point::new(0.0, 0.0), end: Point::new(100.0, 0.0), style: style() };
        assert!(arrow.hit(Point::new(50.0, 7.0), HIT_TOLERANCE));
        assert!(!arrow.hit(Point::new(50.0, 20.0), HIT_TOLERANCE));
        assert_eq!(arrow.move_handle(), Some(Point::new(50.0, 0.0)));
        let moved = arrow.translated(Size::new(10.0, 5.0));
        assert_eq!(moved.handles(), vec![Point::new(10.0, 5.0), Point::new(110.0, 5.0)]);

        let pen = Annotation::Pen { points: vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0), Point::new(20.0, 0.0)], style: style() };
        assert_eq!(pen.move_handle(), Some(Point::new(10.0, 0.0)));
        assert!(pen.hit(Point::new(15.0, 6.0), HIT_TOLERANCE));
    }

    #[test]
    fn canvas_selects_the_latest_mark_and_edits_it() {
        let mut canvas = AnnotationCanvas::default();
        canvas.begin(AnnotationTool::Rectangle, Point::new(10.0, 10.0), style());
        canvas.update(Point::new(110.0, 60.0));
        canvas.end();
        assert_eq!(canvas.selected(), Some(0));
        assert_eq!(canvas.handle_at(Point::new(111.0, 61.0)), Some(2));
        assert!(canvas.is_on_move_handle(Point::new(60.0, 12.0)));
        assert_eq!(canvas.hit_annotation(Point::new(60.0, 10.0)), Some(0));

        canvas.select(None);
        assert_eq!(canvas.handle_at(Point::new(111.0, 61.0)), None);
        canvas.select(Some(0));
        assert!(canvas.delete_selected());
        assert!(!canvas.has_annotations());
    }

    #[test]
    fn text_tool_starts_no_drag_annotation() {
        let mut canvas = AnnotationCanvas::default();
        canvas.begin(AnnotationTool::Text, Point::new(0.0, 0.0), style());
        assert!(canvas.in_progress().is_none());
    }
}

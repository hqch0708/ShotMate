//! Annotation data model and the math behind each shape. Rendering lives in the UI
//! crate (cairo); everything here is plain data so it can be tested anywhere.
//!
//! Annotations live in the overlay's coordinate space (points, top-left origin), so the
//! same drawing code renders both the live preview and the full-resolution export.

use crate::geometry::{Point, Rect};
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

    pub fn begin(&mut self, tool: AnnotationTool, at: Point, style: AnnotationStyle) {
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
            }
        }
    }

    pub fn add(&mut self, annotation: Annotation) {
        if !annotation.is_empty() {
            self.annotations.push(annotation);
        }
    }

    pub fn undo(&mut self) -> bool {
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
    fn text_tool_starts_no_drag_annotation() {
        let mut canvas = AnnotationCanvas::default();
        canvas.begin(AnnotationTool::Text, Point::new(0.0, 0.0), style());
        assert!(canvas.in_progress().is_none());
    }
}

//! Cairo/Pango rendering of annotations, shared by the live preview and the export.

use gtk4::cairo::{Context, Format, ImageSurface, LineCap, LineJoin};
use gtk4::prelude::*;
use gtk4::{gdk, glib, pango};
use shotmate::annotation::{self, Annotation, AnnotationStyle, PenPath};
use shotmate::geometry::{Rect, Size};
use shotmate::layout;
use std::f64::consts::PI;

fn set_color(cr: &Context, style: &AnnotationStyle) {
    let (r, g, b) = style.color.rgb();
    cr.set_source_rgb(r, g, b);
}

pub fn text_font(style: &AnnotationStyle) -> pango::FontDescription {
    let mut font = pango::FontDescription::new();
    font.set_family("Sans");
    font.set_weight(pango::Weight::Semibold);
    font.set_absolute_size(style.font_size * f64::from(pango::SCALE));
    font
}

pub fn draw_annotations(cr: &Context, annotations: &[Annotation], in_progress: Option<&Annotation>) {
    for annotation in annotations.iter().chain(in_progress) {
        draw_annotation(cr, annotation);
    }
}

pub fn draw_annotation(cr: &Context, annotation: &Annotation) {
    let _ = cr.save();
    cr.set_line_cap(LineCap::Round);
    cr.set_line_join(LineJoin::Round);
    match annotation {
        Annotation::Pen { points, style } => draw_pen(cr, points, style),
        Annotation::Arrow { start, end, style } => draw_arrow(cr, *start, *end, style),
        Annotation::Rectangle { start, end, style } => draw_rectangle(cr, *start, *end, style),
        Annotation::Text { text, origin, style } => {
            set_color(cr, style);
            let layout = pangocairo::functions::create_layout(cr);
            layout.set_text(text);
            layout.set_font_description(Some(&text_font(style)));
            cr.move_to(origin.x, origin.y);
            pangocairo::functions::show_layout(cr, &layout);
        }
    }
    let _ = cr.restore();
}

fn draw_pen(cr: &Context, points: &[shotmate::geometry::Point], style: &AnnotationStyle) {
    set_color(cr, style);
    cr.set_line_width(style.line_width);
    match annotation::pen_path(points, style.line_width) {
        None => {}
        Some(PenPath::Dot { center, diameter }) => {
            cr.arc(center.x, center.y, diameter / 2.0, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
        Some(PenPath::Curve { start, quads, end }) => {
            cr.move_to(start.x, start.y);
            let mut current = start;
            for (control, to) in quads {
                // Cairo only has cubic curves; raise the quadratic to a cubic.
                cr.curve_to(
                    current.x + 2.0 / 3.0 * (control.x - current.x),
                    current.y + 2.0 / 3.0 * (control.y - current.y),
                    to.x + 2.0 / 3.0 * (control.x - to.x),
                    to.y + 2.0 / 3.0 * (control.y - to.y),
                    to.x,
                    to.y,
                );
                current = to;
            }
            cr.line_to(end.x, end.y);
            let _ = cr.stroke();
        }
    }
}

fn draw_arrow(cr: &Context, start: shotmate::geometry::Point, end: shotmate::geometry::Point, style: &AnnotationStyle) {
    let Some(g) = annotation::arrow_geometry(start, end, style.line_width) else { return };
    set_color(cr, style);
    if g.draws_shaft {
        cr.set_line_width(g.shaft_width);
        cr.move_to(g.start.x, g.start.y);
        cr.line_to(g.shaft_end.x, g.shaft_end.y);
        let _ = cr.stroke();
    }
    cr.set_line_width(g.head_stroke_width);
    cr.move_to(g.head[0].x, g.head[0].y);
    cr.line_to(g.head[1].x, g.head[1].y);
    cr.line_to(g.head[2].x, g.head[2].y);
    cr.close_path();
    let _ = cr.fill_preserve();
    let _ = cr.stroke();
}

fn draw_rectangle(cr: &Context, start: shotmate::geometry::Point, end: shotmate::geometry::Point, style: &AnnotationStyle) {
    let rect = annotation::rectangle_rect(start, end);
    set_color(cr, style);
    cr.set_line_width(style.line_width);
    rounded_rect_path(cr, &rect, annotation::rectangle_radius(&rect, style.line_width));
    let _ = cr.stroke();
}

pub fn rounded_rect_path(cr: &Context, rect: &Rect, radius: f64) {
    let (x, y, w, h) = (rect.x, rect.y, rect.width, rect.height);
    let r = radius.max(0.0).min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 3.0 * PI / 2.0);
    cr.close_path();
}

/// The cropped, annotated screenshot ready to be copied or saved.
pub struct RenderedScreenshot {
    pub surface: ImageSurface,
}

impl RenderedScreenshot {
    pub fn texture(&self) -> gdk::MemoryTexture {
        texture_from_surface(&self.surface)
    }

    pub fn png_bytes(&self) -> glib::Bytes {
        self.texture().save_to_png_bytes()
    }
}

pub fn texture_from_surface(surface: &ImageSurface) -> gdk::MemoryTexture {
    surface.flush();
    let stride = surface.stride() as usize;
    let mut copy = vec![0u8; stride * surface.height() as usize];
    // `with_data` fails only while another borrow of the surface is alive, which never happens here.
    surface
        .with_data(|data| {
            let len = copy.len();
            copy.copy_from_slice(&data[..len]);
        })
        .expect("surface data is readable");
    if surface.format() == Format::Rgb24 {
        // The fourth byte is padding with arbitrary content; GDK would read it as alpha.
        copy.chunks_exact_mut(4).for_each(|px| px[3] = 0xff);
    }
    let format = gdk::MemoryFormat::B8g8r8a8Premultiplied;
    gdk::MemoryTexture::new(surface.width(), surface.height(), format, &glib::Bytes::from_owned(copy), stride)
}

/// Copies `rect` of `image` into a new surface.
pub fn crop_surface(image: &ImageSurface, rect: layout::PixelRect) -> Option<ImageSurface> {
    let cropped = ImageSurface::create(Format::Rgb24, rect.width, rect.height).ok()?;
    {
        let cr = Context::new(&cropped).ok()?;
        cr.set_source_surface(image, -f64::from(rect.x), -f64::from(rect.y)).ok()?;
        cr.paint().ok()?;
    }
    Some(cropped)
}

/// Crops the frozen screen image to the selection and burns annotations in at the image's
/// native pixel density.
pub fn render_screenshot(
    image: &ImageSurface,
    view: Size,
    selection: &Rect,
    annotations: &[Annotation],
) -> Option<RenderedScreenshot> {
    let region = layout::export_region(selection, view, image.width() as u32, image.height() as u32)?;
    let px = region.pixels;
    let output = ImageSurface::create(Format::ARgb32, px.width, px.height).ok()?;
    {
        let cr = Context::new(&output).ok()?;
        cr.set_source_surface(image, -f64::from(px.x), -f64::from(px.y)).ok()?;
        cr.paint().ok()?;
        // Map overlay coordinates (points) onto the cropped pixels.
        cr.scale(region.scale_x, region.scale_y);
        cr.translate(-f64::from(px.x) / region.scale_x, -f64::from(px.y) / region.scale_y);
        draw_annotations(&cr, annotations, None);
    }
    Some(RenderedScreenshot { surface: output })
}

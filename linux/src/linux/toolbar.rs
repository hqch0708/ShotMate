use super::tool_state::ToolState;
use gtk4::cairo::{Context, LineCap, LineJoin};
use gtk4::prelude::*;
use gtk4::{self as gtk};
use shotmate::annotation::{AnnotationColor, AnnotationTool};
use shotmate::geometry::Rect;
use shotmate::settings::AfterCaptureAction;
use std::f64::consts::PI;
use std::rc::Rc;

pub struct ToolbarActions {
    pub undo: Rc<dyn Fn()>,
    pub cancel: Rc<dyn Fn()>,
    pub save_as: Rc<dyn Fn()>,
    pub primary: Rc<dyn Fn()>,
}

/// The small floating bar shown next to the selection.
pub struct Toolbar {
    pub widget: gtk::Box,
    state: Rc<ToolState>,
    tool_buttons: Vec<(AnnotationTool, gtk::Button)>,
    swatches: Vec<gtk::DrawingArea>,
    weight_button: gtk::Button,
    weight_area: gtk::DrawingArea,
    undo_button: gtk::Button,
}

const ICON: (f64, f64, f64) = (0.95, 0.95, 0.95);

fn flat_button(tooltip: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("sm-button");
    button.set_focusable(false);
    button.set_focus_on_click(false);
    button.set_tooltip_text(Some(tooltip));
    button
}

fn icon_area(draw: impl Fn(&Context) + 'static) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(28);
    area.set_content_height(28);
    area.set_draw_func(move |_, cr, width, height| {
        let _ = cr.save();
        // Icons are drawn on a 16×16 grid centered in the button.
        cr.translate(f64::from(width) / 2.0 - 8.0, f64::from(height) / 2.0 - 8.0);
        cr.set_source_rgb(ICON.0, ICON.1, ICON.2);
        cr.set_line_cap(LineCap::Round);
        cr.set_line_join(LineJoin::Round);
        draw(cr);
        let _ = cr.restore();
    });
    area
}

fn draw_pen_icon(cr: &Context) {
    cr.set_line_width(2.4);
    cr.move_to(4.0, 12.0);
    cr.line_to(11.5, 4.5);
    let _ = cr.stroke();
    cr.move_to(2.5, 13.5);
    cr.line_to(4.0, 10.0);
    cr.line_to(6.0, 12.0);
    cr.close_path();
    let _ = cr.fill();
}

fn draw_arrow_icon(cr: &Context) {
    cr.set_line_width(2.0);
    cr.move_to(3.0, 13.0);
    cr.line_to(11.0, 5.0);
    let _ = cr.stroke();
    cr.move_to(13.0, 3.0);
    cr.line_to(7.5, 4.0);
    cr.line_to(12.0, 8.5);
    cr.close_path();
    let _ = cr.fill();
}

fn draw_rectangle_icon(cr: &Context) {
    cr.set_line_width(2.0);
    super::draw::rounded_rect_path(cr, &Rect::new(2.5, 3.5, 11.0, 9.0), 1.5);
    let _ = cr.stroke();
}

fn draw_text_icon(cr: &Context) {
    cr.set_line_width(2.2);
    cr.set_line_cap(LineCap::Butt);
    cr.move_to(3.0, 3.8);
    cr.line_to(13.0, 3.8);
    cr.move_to(8.0, 3.8);
    cr.line_to(8.0, 13.5);
    let _ = cr.stroke();
}

fn tool_icon(tool: AnnotationTool) -> gtk::DrawingArea {
    match tool {
        AnnotationTool::Pen => icon_area(draw_pen_icon),
        AnnotationTool::Arrow => icon_area(draw_arrow_icon),
        AnnotationTool::Rectangle => icon_area(draw_rectangle_icon),
        AnnotationTool::Text => icon_area(draw_text_icon),
    }
}

fn symbolic_button(icon: &str, tooltip: &str) -> gtk::Button {
    let button = flat_button(tooltip);
    let image = gtk::Image::from_icon_name(icon);
    image.set_pixel_size(16);
    button.set_child(Some(&image));
    button
}

fn divider() -> gtk::Separator {
    let separator = gtk::Separator::new(gtk::Orientation::Vertical);
    separator.add_css_class("sm-divider");
    separator
}

impl Toolbar {
    pub fn new(state: Rc<ToolState>, primary_action: AfterCaptureAction, actions: ToolbarActions) -> Rc<Toolbar> {
        let widget = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        widget.add_css_class("sm-toolbar");
        widget.set_halign(gtk::Align::Start);
        widget.set_valign(gtk::Align::Start);
        // Keeps the cursor an arrow even though the overlay behind it uses a crosshair.
        widget.set_cursor_from_name(Some("default"));

        let mut tool_buttons = Vec::new();
        for tool in AnnotationTool::ALL {
            let button = flat_button(&format!("{} ({})", tool.title(), tool.key().to_ascii_uppercase()));
            button.set_child(Some(&tool_icon(tool)));
            let state = state.clone();
            button.connect_clicked(move |_| state.toggle_tool(tool));
            widget.append(&button);
            tool_buttons.push((tool, button));
        }

        widget.append(&divider());

        let swatch_box = gtk::Box::new(gtk::Orientation::Horizontal, 1);
        swatch_box.set_margin_start(3);
        swatch_box.set_margin_end(3);
        let mut swatches = Vec::new();
        for color in AnnotationColor::ALL {
            let button = flat_button(color.title());
            button.add_css_class("sm-swatch");
            let area = gtk::DrawingArea::new();
            area.set_content_width(22);
            area.set_content_height(22);
            let draw_state = state.clone();
            area.set_draw_func(move |_, cr, w, h| {
                let (r, g, b) = color.rgb();
                let (cx, cy) = (f64::from(w) / 2.0, f64::from(h) / 2.0);
                cr.arc(cx, cy, 7.0, 0.0, 2.0 * PI);
                cr.set_source_rgb(r, g, b);
                let _ = cr.fill_preserve();
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.35);
                cr.set_line_width(1.0);
                let _ = cr.stroke();
                if draw_state.color() == color {
                    cr.arc(cx, cy, 9.5, 0.0, 2.0 * PI);
                    cr.set_source_rgb(0.04, 0.52, 1.0);
                    cr.set_line_width(2.0);
                    let _ = cr.stroke();
                }
            });
            button.set_child(Some(&area));
            let state = state.clone();
            button.connect_clicked(move |_| state.set_color(color));
            swatch_box.append(&button);
            swatches.push(area);
        }
        widget.append(&swatch_box);

        let weight_button = flat_button("");
        let weight_state = state.clone();
        let weight_area = icon_area(|_| {});
        weight_area.set_draw_func(move |_, cr, w, h| {
            let (r, g, b) = weight_state.color().rgb();
            let (bar_w, bar_h) = (16.0, weight_state.weight().line_width() + 1.0);
            let (x, y) = ((f64::from(w) - bar_w) / 2.0, (f64::from(h) - bar_h) / 2.0);
            super::draw::rounded_rect_path(cr, &Rect::new(x, y, bar_w, bar_h), bar_h / 2.0);
            cr.set_source_rgb(r, g, b);
            let _ = cr.fill_preserve();
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.35);
            cr.set_line_width(0.5);
            let _ = cr.stroke();
        });
        weight_button.set_child(Some(&weight_area));
        let click_state = state.clone();
        weight_button.connect_clicked(move |_| click_state.cycle_weight());
        widget.append(&weight_button);

        widget.append(&divider());

        let undo_button = symbolic_button("edit-undo-symbolic", "Undo (Ctrl+Z)");
        let undo = actions.undo.clone();
        undo_button.connect_clicked(move |_| undo());
        widget.append(&undo_button);

        let cancel_button = symbolic_button("window-close-symbolic", "Cancel (Esc)");
        let cancel = actions.cancel.clone();
        cancel_button.connect_clicked(move |_| cancel());
        widget.append(&cancel_button);

        let save_button = symbolic_button("document-save-symbolic", "Save As… (Ctrl+S)");
        let save_as = actions.save_as.clone();
        save_button.connect_clicked(move |_| save_as());
        widget.append(&save_button);

        let primary_button = gtk::Button::new();
        primary_button.add_css_class("sm-primary");
        primary_button.set_focusable(false);
        primary_button.set_focus_on_click(false);
        primary_button.set_tooltip_text(Some(&format!("{} (Enter)", primary_action.button_title())));
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 5);
        let icon = gtk::Image::from_icon_name(primary_action.button_icon());
        icon.set_pixel_size(14);
        content.append(&icon);
        content.append(&gtk::Label::new(Some(primary_action.button_title())));
        primary_button.set_child(Some(&content));
        let primary = actions.primary.clone();
        primary_button.connect_clicked(move |_| primary());
        widget.append(&primary_button);

        let toolbar = Rc::new(Toolbar { widget, state, tool_buttons, swatches, weight_button, weight_area, undo_button });
        toolbar.refresh();
        toolbar
    }

    /// Syncs button highlights with the shared tool state.
    pub fn refresh(&self) {
        for (tool, button) in &self.tool_buttons {
            if self.state.tool() == Some(*tool) {
                button.add_css_class("selected");
            } else {
                button.remove_css_class("selected");
            }
        }
        for area in &self.swatches {
            area.queue_draw();
        }
        self.weight_area.queue_draw();
        self.weight_button.set_tooltip_text(Some(&format!("Thickness: {}", self.state.weight().title())));
        self.undo_button.set_sensitive(self.state.can_undo());
    }
}

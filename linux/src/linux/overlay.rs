//! One full-screen overlay window: the frozen image of a single monitor with selection,
//! annotation and keyboard handling on top. Mirrors `CaptureOverlay.swift`.

use super::coordinator::{CaptureOutput, Coordinator};
use super::draw::{self, RenderedScreenshot};
use super::toolbar::{Toolbar, ToolbarActions};
use super::tool_state::ToolState;
use gtk4::cairo::{self, Context, ImageSurface};
use gtk4::prelude::*;
use gtk4::{self as gtk, gdk, glib, pango};
use shotmate::annotation::{Annotation, AnnotationCanvas, AnnotationStyle, AnnotationTool};
use shotmate::geometry::{Point, Rect, Size};
use shotmate::layout;
use shotmate::selection::{self, SelectionHandle, SelectionManager};
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

/// Horizontal distance from the text field's edge to its first glyph (border + padding).
const TEXT_INSET_X: f64 = 3.0;
/// Vertical distance from the text field's top to its text line (border).
const TEXT_INSET_Y: f64 = 1.0;

#[derive(Clone)]
enum DragMode {
    None,
    /// `previous` is the selection to restore when a stray click would otherwise discard marks.
    Creating { anchor: Point, previous: Option<Rect> },
    Moving { start: Rect, mouse: Point },
    Resizing { handle: SelectionHandle, start: Rect, mouse: Point },
    Annotating,
    MovingAnnotation { index: usize, start: Annotation, mouse: Point },
    ReshapingAnnotation { index: usize, handle: usize, start: Annotation },
}

struct TextEdit {
    widget: gtk::Text,
    style: AnnotationStyle,
    /// Top-left corner of the field in overlay points.
    origin: Point,
}

struct State {
    selection: SelectionManager,
    drag: DragMode,
    canvas: AnnotationCanvas,
    text: Option<TextEdit>,
    pointer: Option<Point>,
    drag_start: Point,
    last_press: Option<(Instant, Point)>,
    size: Size,
}

pub struct Overlay {
    pub window: gtk::Window,
    area: gtk::DrawingArea,
    overlay: gtk::Overlay,
    toolbar: Rc<Toolbar>,
    monitor: gdk::Monitor,
    image: ImageSurface,
    tool_state: Rc<ToolState>,
    coordinator: Weak<Coordinator>,
    st: RefCell<State>,
}

fn double_click_limits() -> (Duration, f64) {
    let settings = gtk::Settings::default();
    let time = settings.as_ref().map_or(400, |s| s.gtk_double_click_time()).max(100) as u64;
    let distance = settings.as_ref().map_or(5, |s| s.gtk_double_click_distance()).max(2);
    (Duration::from_millis(time), f64::from(distance))
}

impl Overlay {
    pub fn new(
        monitor: gdk::Monitor,
        geometry: Rect,
        image: ImageSurface,
        tool_state: Rc<ToolState>,
        coordinator: Weak<Coordinator>,
    ) -> Rc<Overlay> {
        let primary_action = coordinator.upgrade().map_or(shotmate::settings::AfterCaptureAction::Copy, |c| c.primary_action());
        let size = geometry.size();
        let texture = draw::texture_from_surface(&image);

        let overlay = Rc::new_cyclic(|weak: &Weak<Overlay>| {
            let window = gtk::Window::new();
            window.set_decorated(false);
            window.set_resizable(false);
            window.set_title(Some("ShotMate Capture"));
            window.set_default_size(geometry.width as i32, geometry.height as i32);
            window.add_css_class("shotmate-overlay");

            let picture = gtk::Picture::for_paintable(&texture);
            picture.set_content_fit(gtk::ContentFit::Fill);
            picture.set_can_shrink(true);
            picture.set_can_target(false);

            let area = gtk::DrawingArea::new();
            area.set_hexpand(true);
            area.set_vexpand(true);
            area.set_cursor_from_name(Some("crosshair"));

            let weak_for = |f: fn(&Rc<Overlay>)| {
                let weak = weak.clone();
                Rc::new(move || {
                    if let Some(this) = weak.upgrade() {
                        f(&this);
                    }
                }) as Rc<dyn Fn()>
            };
            let toolbar = Toolbar::new(
                tool_state.clone(),
                primary_action,
                ToolbarActions {
                    undo: weak_for(|o| {
                        o.undo();
                    }),
                    cancel: weak_for(|o| {
                        if let Some(c) = o.coordinator.upgrade() {
                            c.cancel();
                        }
                    }),
                    save_as: weak_for(|o| o.finish(CaptureOutput::SaveAs)),
                    primary: weak_for(|o| o.finish(CaptureOutput::Primary)),
                },
            );
            toolbar.widget.set_visible(false);

            let container = gtk::Overlay::new();
            container.set_child(Some(&picture));
            container.add_overlay(&area);
            container.add_overlay(&toolbar.widget);
            window.set_child(Some(&container));

            Overlay {
                window,
                area,
                overlay: container,
                toolbar,
                monitor,
                image,
                tool_state,
                coordinator,
                st: RefCell::new(State {
                    selection: SelectionManager::new(Rect::new(0.0, 0.0, size.width, size.height)),
                    drag: DragMode::None,
                    canvas: AnnotationCanvas::default(),
                    text: None,
                    pointer: None,
                    drag_start: Point::default(),
                    last_press: None,
                    size,
                }),
            }
        });
        overlay.connect_controllers();
        overlay
    }

    pub fn show(&self) {
        self.window.fullscreen_on_monitor(&self.monitor);
        self.window.present();
    }

    pub fn hide(&self) {
        self.window.set_visible(false);
    }

    pub fn close(&self) {
        // Often called from inside one of the window's own event handlers.
        self.window.set_visible(false);
        let window = self.window.clone();
        glib::idle_add_local_once(move || window.destroy());
    }

    pub fn has_selection(&self) -> bool {
        self.st.borrow().selection.rect().is_some()
    }

    pub fn has_annotations(&self) -> bool {
        self.st.borrow().canvas.has_annotations()
    }

    /// Called by the coordinator when the user starts selecting on another display.
    pub fn clear_selection(self: &Rc<Self>) {
        self.commit_text_editing();
        {
            let mut st = self.st.borrow_mut();
            st.selection.clear();
            st.drag = DragMode::None;
        }
        self.toolbar.widget.set_visible(false);
        self.area.queue_draw();
    }

    /// Renders the selection plus annotations at the display's native pixel density.
    pub fn render(self: &Rc<Self>) -> Option<RenderedScreenshot> {
        self.commit_text_editing();
        let st = self.st.borrow();
        let rect = st.selection.rect().filter(|r| r.width >= 1.0 && r.height >= 1.0)?;
        draw::render_screenshot(&self.image, st.size, &rect, st.canvas.annotations())
    }

    fn finish(self: &Rc<Self>, output: CaptureOutput) {
        if let Some(coordinator) = self.coordinator.upgrade() {
            coordinator.finish(output, self);
        }
    }

    // MARK: - Controllers

    fn connect_controllers(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);

        self.area.set_draw_func({
            let weak = weak.clone();
            move |_, cr, width, height| {
                if let Some(this) = weak.upgrade() {
                    this.draw(cr, f64::from(width), f64::from(height));
                }
            }
        });
        self.area.connect_resize({
            let weak = weak.clone();
            move |_, width, height| {
                if let Some(this) = weak.upgrade() {
                    let mut st = this.st.borrow_mut();
                    st.size = Size::new(f64::from(width), f64::from(height));
                    let bounds = Rect::new(0.0, 0.0, st.size.width, st.size.height);
                    st.selection.set_bounds(bounds);
                }
            }
        });

        let drag = gtk::GestureDrag::new();
        drag.set_button(gdk::BUTTON_PRIMARY);
        drag.connect_drag_begin({
            let weak = weak.clone();
            move |gesture, x, y| {
                if let Some(this) = weak.upgrade() {
                    this.st.borrow_mut().drag_start = Point::new(x, y);
                    let ctrl = gesture.current_event_state().contains(gdk::ModifierType::CONTROL_MASK);
                    this.mouse_down(Point::new(x, y), ctrl);
                }
            }
        });
        drag.connect_drag_update({
            let weak = weak.clone();
            move |_, dx, dy| {
                if let Some(this) = weak.upgrade() {
                    let start = this.st.borrow().drag_start;
                    this.mouse_dragged(Point::new(start.x + dx, start.y + dy));
                }
            }
        });
        drag.connect_drag_end({
            let weak = weak.clone();
            move |_, _, _| {
                if let Some(this) = weak.upgrade() {
                    this.mouse_up();
                }
            }
        });
        self.area.add_controller(drag);

        let right_click = gtk::GestureClick::new();
        right_click.set_button(gdk::BUTTON_SECONDARY);
        right_click.connect_pressed({
            let weak = weak.clone();
            move |_, _, _, _| {
                if let Some(coordinator) = weak.upgrade().and_then(|t| t.coordinator.upgrade()) {
                    coordinator.cancel();
                }
            }
        });
        self.area.add_controller(right_click);

        let motion = gtk::EventControllerMotion::new();
        motion.connect_motion({
            let weak = weak.clone();
            move |_, x, y| {
                if let Some(this) = weak.upgrade() {
                    this.st.borrow_mut().pointer = Some(Point::new(x, y));
                    if matches!(this.st.borrow().drag, DragMode::None) {
                        this.update_cursor();
                    }
                }
            }
        });
        self.area.add_controller(motion);

        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed({
            let weak = weak.clone();
            move |_, keyval, _, state| match weak.upgrade() {
                Some(this) => this.key_pressed(keyval, state),
                None => glib::Propagation::Proceed,
            }
        });
        self.window.add_controller(keys);

        self.tool_state.subscribe({
            let weak = weak.clone();
            move || {
                if let Some(this) = weak.upgrade() {
                    this.toolbar.refresh();
                    this.commit_text_editing();
                    this.update_cursor();
                }
            }
        });
    }

    // MARK: - Mouse

    fn mouse_down(self: &Rc<Self>, point: Point, ctrl: bool) {
        let (limit_time, limit_distance) = double_click_limits();
        let is_double = {
            let mut st = self.st.borrow_mut();
            let double = st.last_press.is_some_and(|(at, p)| at.elapsed() < limit_time && p.distance(point) <= limit_distance);
            st.last_press = Some((Instant::now(), point));
            double
        };

        if self.st.borrow().text.is_some() {
            self.commit_text_editing();
            return;
        }

        enum Action {
            ReshapeAnnotation(usize, usize, Annotation),
            MoveAnnotation(usize, Annotation),
            Resize(SelectionHandle, Rect),
            Annotate(AnnotationTool),
            EditText,
            Finish,
            Move(Rect),
            NewSelection,
        }

        let tool = self.tool_state.tool();
        let action = {
            let st = self.st.borrow();
            match st.selection.rect() {
                Some(rect) => {
                    let selected = st.canvas.selected().and_then(|i| st.canvas.annotations().get(i).map(|a| (i, a.clone())));
                    if let (Some((index, annotation)), Some(handle)) = (&selected, st.canvas.handle_at(point)) {
                        Action::ReshapeAnnotation(*index, handle, annotation.clone())
                    } else if let (Some((index, annotation)), true) = (&selected, st.canvas.is_on_move_handle(point)) {
                        Action::MoveAnnotation(*index, annotation.clone())
                    } else if let Some(handle) = st.selection.handle_at(point) {
                        Action::Resize(handle, rect)
                    } else if let (None, true, Some(index)) = (tool, rect.contains(point), st.canvas.hit_annotation(point)) {
                        Action::MoveAnnotation(index, st.canvas.annotations()[index].clone())
                    } else if tool.is_some() && ctrl && rect.contains(point) {
                        Action::Move(rect)
                    } else if let (Some(tool), true) = (tool, rect.contains(point)) {
                        if tool == AnnotationTool::Text { Action::EditText } else { Action::Annotate(tool) }
                    } else if tool.is_none() && rect.contains(point) {
                        if is_double { Action::Finish } else { Action::Move(rect) }
                    } else {
                        Action::NewSelection
                    }
                }
                None => Action::NewSelection,
            }
        };

        match action {
            Action::ReshapeAnnotation(index, handle, start) => {
                let mut st = self.st.borrow_mut();
                st.canvas.select(Some(index));
                st.drag = DragMode::ReshapingAnnotation { index, handle, start };
            }
            Action::MoveAnnotation(index, start) => {
                {
                    let mut st = self.st.borrow_mut();
                    st.canvas.select(Some(index));
                    st.drag = DragMode::MovingAnnotation { index, start, mouse: point };
                }
                self.area.set_cursor_from_name(Some("grabbing"));
                self.area.queue_draw();
            }
            Action::Resize(handle, start) => {
                self.st.borrow_mut().drag = DragMode::Resizing { handle, start, mouse: point };
                self.toolbar.widget.set_visible(false);
            }
            Action::Annotate(tool) => {
                let style = self.tool_state.style();
                let mut st = self.st.borrow_mut();
                st.canvas.begin(tool, point, style);
                st.drag = DragMode::Annotating;
                drop(st);
                self.area.queue_draw();
            }
            Action::EditText => self.begin_text_editing(point),
            Action::Finish => self.finish(CaptureOutput::Primary),
            Action::Move(start) => {
                if tool.is_none() {
                    self.st.borrow_mut().canvas.select(None);
                }
                self.st.borrow_mut().drag = DragMode::Moving { start, mouse: point };
                self.area.set_cursor_from_name(Some("grabbing"));
                self.toolbar.widget.set_visible(false);
            }
            Action::NewSelection => {
                if let Some(coordinator) = self.coordinator.upgrade() {
                    if !coordinator.begin_selection(self) {
                        return;
                    }
                }
                {
                    let mut st = self.st.borrow_mut();
                    // Marks already made are kept; a stray click outside restores the previous selection.
                    let previous = if st.canvas.has_annotations() { st.selection.rect() } else { None };
                    st.selection.clear();
                    st.drag = DragMode::Creating { anchor: point, previous };
                }
                self.toolbar.widget.set_visible(false);
                self.area.queue_draw();
            }
        }
    }

    fn mouse_dragged(self: &Rc<Self>, point: Point) {
        {
            let mut st = self.st.borrow_mut();
            let drag = st.drag.clone();
            match drag {
                DragMode::Creating { anchor, .. } => {
                    let rect = st.selection.rect_from(anchor, st.selection.clamp_point(point));
                    st.selection.set(Some(rect));
                }
                DragMode::Moving { start, mouse } => {
                    let rect = st.selection.moved(&start, Size::new(point.x - mouse.x, point.y - mouse.y));
                    st.selection.set(Some(rect));
                }
                DragMode::Resizing { handle, start, mouse } => {
                    let rect = st.selection.resized(&start, handle, Size::new(point.x - mouse.x, point.y - mouse.y));
                    st.selection.set(Some(rect));
                }
                DragMode::Annotating => st.canvas.update(point),
                DragMode::MovingAnnotation { index, start, mouse } => {
                    let moved = start.translated(Size::new(point.x - mouse.x, point.y - mouse.y));
                    st.canvas.replace(index, moved);
                }
                DragMode::ReshapingAnnotation { index, handle, start } => {
                    st.canvas.replace(index, start.with_handle_moved(handle, point));
                }
                DragMode::None => return,
            }
        }
        self.area.queue_draw();
    }

    fn mouse_up(self: &Rc<Self>) {
        let drag = self.st.borrow().drag.clone();
        match drag {
            DragMode::Creating { previous, .. } => {
                let mut st = self.st.borrow_mut();
                let big_enough = st
                    .selection
                    .rect()
                    .is_some_and(|r| r.width >= SelectionManager::MINIMUM_SIZE && r.height >= SelectionManager::MINIMUM_SIZE);
                // A click without a drag selects the whole display, unless that would discard a selection with marks.
                if !big_enough {
                    let rect = previous.unwrap_or_else(|| st.selection.bounds());
                    st.selection.set(Some(rect));
                }
            }
            DragMode::Annotating => {
                let can_undo = {
                    let mut st = self.st.borrow_mut();
                    st.canvas.end();
                    st.canvas.has_annotations()
                };
                self.tool_state.set_can_undo(can_undo);
            }
            _ => {}
        }
        self.st.borrow_mut().drag = DragMode::None;
        self.area.queue_draw();
        self.layout_toolbar();
        self.update_cursor();
    }

    // MARK: - Keyboard

    fn key_pressed(self: &Rc<Self>, keyval: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        // While typing a text annotation, the text field owns the keyboard.
        if self.st.borrow().text.is_some() {
            return glib::Propagation::Proceed;
        }
        let modifiers = state
            & (gdk::ModifierType::CONTROL_MASK
                | gdk::ModifierType::ALT_MASK
                | gdk::ModifierType::SHIFT_MASK
                | gdk::ModifierType::SUPER_MASK
                | gdk::ModifierType::META_MASK);
        let has_selection = self.has_selection();
        let coordinator = self.coordinator.upgrade();

        match keyval {
            gdk::Key::Escape => {
                if let Some(c) = coordinator {
                    c.cancel();
                }
                return glib::Propagation::Stop;
            }
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::ISO_Enter => {
                if has_selection {
                    self.finish(CaptureOutput::Primary);
                }
                return glib::Propagation::Stop;
            }
            gdk::Key::Delete | gdk::Key::BackSpace => {
                let (deleted, can_undo) = {
                    let mut st = self.st.borrow_mut();
                    (st.canvas.delete_selected(), st.canvas.has_annotations())
                };
                if deleted {
                    self.tool_state.set_can_undo(can_undo);
                    self.area.queue_draw();
                }
                return glib::Propagation::Stop;
            }
            gdk::Key::Left | gdk::Key::Right | gdk::Key::Up | gdk::Key::Down => {
                let step = if modifiers.contains(gdk::ModifierType::SHIFT_MASK) { 10.0 } else { 1.0 };
                let delta = match keyval {
                    gdk::Key::Left => Size::new(-step, 0.0),
                    gdk::Key::Right => Size::new(step, 0.0),
                    gdk::Key::Up => Size::new(0.0, -step),
                    _ => Size::new(0.0, step),
                };
                self.nudge_selection(delta);
                return glib::Propagation::Stop;
            }
            _ => {}
        }

        let letter = keyval.to_lower().to_unicode().map(|c| c.to_ascii_lowercase());
        if modifiers == gdk::ModifierType::CONTROL_MASK {
            match letter {
                Some('z') => {
                    self.undo();
                }
                Some('c') => {
                    if has_selection {
                        self.finish(CaptureOutput::Copy);
                    }
                }
                Some('s') => {
                    if has_selection {
                        self.finish(CaptureOutput::SaveAs);
                    }
                }
                Some('w') => {
                    if let Some(c) = coordinator {
                        c.cancel();
                    }
                }
                _ => return glib::Propagation::Proceed,
            }
            return glib::Propagation::Stop;
        }

        if modifiers.is_empty() && has_selection {
            if let Some(tool) = letter.and_then(AnnotationTool::from_key) {
                self.tool_state.toggle_tool(tool);
                return glib::Propagation::Stop;
            }
        }
        glib::Propagation::Proceed
    }

    fn undo(self: &Rc<Self>) -> bool {
        if self.st.borrow().text.is_some() {
            self.cancel_text_editing();
            return true;
        }
        let (undone, can_undo) = {
            let mut st = self.st.borrow_mut();
            let undone = st.canvas.undo();
            (undone, st.canvas.has_annotations())
        };
        self.tool_state.set_can_undo(can_undo);
        self.area.queue_draw();
        undone
    }

    fn nudge_selection(self: &Rc<Self>, delta: Size) {
        {
            let mut st = self.st.borrow_mut();
            let Some(rect) = st.selection.rect() else { return };
            let moved = st.selection.moved(&rect, delta);
            st.selection.set(Some(moved));
        }
        self.area.queue_draw();
        self.layout_toolbar();
    }

    // MARK: - Toolbar

    fn layout_toolbar(&self) {
        let (rect, bounds) = {
            let st = self.st.borrow();
            (st.selection.rect(), st.selection.bounds())
        };
        let Some(rect) = rect else {
            self.toolbar.widget.set_visible(false);
            return;
        };
        // Hidden widgets measure as zero, and measuring includes the margins used for
        // positioning, so show it and clear them first.
        self.toolbar.widget.set_visible(true);
        self.toolbar.widget.set_margin_start(0);
        self.toolbar.widget.set_margin_top(0);
        let (_, natural) = self.toolbar.widget.preferred_size();
        let size = Size::new(f64::from(natural.width()), f64::from(natural.height()));
        let origin = layout::toolbar_origin(&rect, size, &bounds);
        self.toolbar.widget.set_margin_start(origin.x.round() as i32);
        self.toolbar.widget.set_margin_top(origin.y.round() as i32);
    }

    // MARK: - Text annotations

    fn begin_text_editing(self: &Rc<Self>, point: Point) {
        let style = self.tool_state.style();
        let field = gtk::Text::new();
        field.add_css_class("sm-text-field");
        field.add_css_class(&format!("sm-caret-{}", style.color.name()));
        field.set_halign(gtk::Align::Start);
        field.set_valign(gtk::Align::Start);

        let attributes = pango::AttrList::new();
        attributes.insert(pango::AttrFontDesc::new(&draw::text_font(&style)));
        let (r, g, b) = style.color.rgb();
        let channel = |v: f64| (v * 65535.0).round() as u16;
        attributes.insert(pango::AttrColor::new_foreground(channel(r), channel(g), channel(b)));
        field.set_attributes(Some(&attributes));

        let (_, height, _, _) = field.measure(gtk::Orientation::Vertical, -1);
        let origin = Point::new((point.x - TEXT_INSET_X).round(), (point.y - f64::from(height) / 2.0).round());
        field.set_margin_start(origin.x as i32);
        field.set_margin_top(origin.y as i32);
        fit_text_field(&field, &attributes);

        let weak = Rc::downgrade(self);
        field.connect_changed({
            let attributes = attributes.clone();
            move |field| fit_text_field(field, &attributes)
        });
        field.connect_activate({
            let weak = weak.clone();
            move |_| {
                if let Some(this) = weak.upgrade() {
                    this.commit_text_editing();
                }
            }
        });

        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed({
            let weak = weak.clone();
            move |_, keyval, _, state| {
                let Some(this) = weak.upgrade() else { return glib::Propagation::Proceed };
                let ctrl_only = (state & gtk::accelerator_get_default_mod_mask()) == gdk::ModifierType::CONTROL_MASK;
                if keyval == gdk::Key::Escape {
                    this.commit_text_editing();
                    glib::Propagation::Stop
                } else if ctrl_only && keyval.to_lower() == gdk::Key::z {
                    this.cancel_text_editing();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            }
        });
        field.add_controller(keys);

        let focus = gtk::EventControllerFocus::new();
        focus.connect_leave({
            let weak = weak.clone();
            move |_| {
                if let Some(this) = weak.upgrade() {
                    this.commit_text_editing();
                }
            }
        });
        field.add_controller(focus);

        self.overlay.add_overlay(&field);
        self.st.borrow_mut().text = Some(TextEdit { widget: field.clone(), style, origin });
        glib::idle_add_local_once(move || {
            field.grab_focus();
        });
        self.update_cursor();
    }

    fn take_text_edit(self: &Rc<Self>) -> Option<TextEdit> {
        let edit = self.st.borrow_mut().text.take()?;
        let widget = edit.widget.clone();
        widget.set_visible(false);
        let overlay = self.overlay.clone();
        // Removing the widget from inside its own signal handler is unsafe; do it afterwards.
        glib::idle_add_local_once(move || overlay.remove_overlay(&widget));
        Some(edit)
    }

    pub fn commit_text_editing(self: &Rc<Self>) {
        let Some(edit) = self.take_text_edit() else { return };
        let annotation = Annotation::Text {
            text: edit.widget.text().to_string(),
            origin: Point::new(edit.origin.x + TEXT_INSET_X, edit.origin.y + TEXT_INSET_Y),
            style: edit.style,
        };
        let can_undo = {
            let mut st = self.st.borrow_mut();
            st.canvas.add(annotation);
            st.canvas.has_annotations()
        };
        self.tool_state.set_can_undo(can_undo);
        self.area.queue_draw();
    }

    fn cancel_text_editing(self: &Rc<Self>) {
        let _ = self.take_text_edit();
        self.area.queue_draw();
    }

    // MARK: - Cursor

    pub fn update_cursor(&self) {
        let name = self.cursor_name();
        self.area.set_cursor_from_name(Some(name));
    }

    fn cursor_name(&self) -> &'static str {
        let st = self.st.borrow();
        let Some(rect) = st.selection.rect() else { return "crosshair" };
        let Some(point) = st.pointer else { return "crosshair" };
        if st.canvas.handle_at(point).is_some() {
            return "crosshair";
        }
        if st.canvas.is_on_move_handle(point) {
            return "grab";
        }
        if let Some(handle) = st.selection.handle_at(point) {
            return handle.cursor_name();
        }
        if self.tool_state.tool().is_none() && rect.contains(point) && st.canvas.hit_annotation(point).is_some() {
            return "grab";
        }
        if rect.contains(point) {
            return match self.tool_state.tool() {
                Some(AnnotationTool::Text) => "text",
                Some(_) => "crosshair",
                None => "grab",
            };
        }
        if st.canvas.has_annotations() { "default" } else { "crosshair" }
    }

    // MARK: - Drawing

    fn draw(&self, cr: &Context, width: f64, height: f64) {
        let Ok(st) = self.st.try_borrow() else { return };
        let selection = st.selection.rect().filter(|r| r.width > 0.0 && r.height > 0.0);

        let _ = cr.save();
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.32);
        match selection {
            None => {
                let _ = cr.paint();
            }
            Some(sel) => {
                cr.set_fill_rule(cairo::FillRule::EvenOdd);
                cr.rectangle(0.0, 0.0, width, height);
                cr.rectangle(sel.x, sel.y, sel.width, sel.height);
                let _ = cr.fill();
            }
        }
        let _ = cr.restore();

        let Some(sel) = selection else { return };

        // Annotations are only visible inside the selection, matching the exported image.
        let _ = cr.save();
        cr.rectangle(sel.x, sel.y, sel.width, sel.height);
        cr.clip();
        draw::draw_annotations(cr, st.canvas.annotations(), st.canvas.in_progress());
        if st.canvas.in_progress().is_none() {
            if let Some(annotation) = st.canvas.selected().and_then(|i| st.canvas.annotations().get(i)) {
                for p in annotation.handles().into_iter().chain(annotation.move_handle()) {
                    draw_handle_dot(cr, p);
                }
            }
        }
        let _ = cr.restore();

        // Thin dark outline under a white line keeps the border visible on any background.
        cr.set_line_width(1.0);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.35);
        cr.rectangle(sel.x - 1.5, sel.y - 1.5, sel.width + 3.0, sel.height + 3.0);
        let _ = cr.stroke();
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.rectangle(sel.x - 0.5, sel.y - 0.5, sel.width + 1.0, sel.height + 1.0);
        let _ = cr.stroke();

        if !matches!(st.drag, DragMode::Creating { .. }) {
            for handle in selection::visible_handles(&sel) {
                draw_handle_dot(cr, handle.point(&sel));
            }
        }

        draw_size_badge(cr, &sel, &st.selection.bounds());
    }
}

fn draw_handle_dot(cr: &Context, p: Point) {
    cr.arc(p.x, p.y, 4.0, 0.0, std::f64::consts::TAU);
    cr.set_source_rgb(1.0, 1.0, 1.0);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.3);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
}

fn fit_text_field(field: &gtk::Text, attributes: &pango::AttrList) {
    let text = field.text();
    let layout = field.create_pango_layout(Some(if text.is_empty() { " " } else { text.as_str() }));
    layout.set_attributes(Some(attributes));
    let (text_width, _) = layout.pixel_size();
    let width = (f64::from(text_width) + 2.0 * TEXT_INSET_X + 12.0).max(40.0).ceil();
    field.set_size_request(width as i32, -1);
}

fn draw_size_badge(cr: &Context, selection: &Rect, bounds: &Rect) {
    let layout = pangocairo::functions::create_layout(cr);
    let mut font = pango::FontDescription::new();
    font.set_family("Monospace");
    font.set_weight(pango::Weight::Medium);
    font.set_absolute_size(11.0 * f64::from(pango::SCALE));
    layout.set_font_description(Some(&font));
    layout.set_text(&layout::size_badge_text(selection));
    let (text_w, text_h) = layout.pixel_size();
    let badge_size = Size::new(f64::from(text_w) + 12.0, f64::from(text_h) + 6.0);
    let origin = layout::badge_origin(selection, badge_size, bounds);

    draw::rounded_rect_path(cr, &Rect::new(origin.x, origin.y, badge_size.width, badge_size.height), 5.0);
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.72);
    let _ = cr.fill();
    cr.set_source_rgb(1.0, 1.0, 1.0);
    cr.move_to(origin.x + 6.0, origin.y + 3.0);
    pangocairo::functions::show_layout(cr, &layout);
}

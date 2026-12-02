use shotmate::annotation::{AnnotationColor, AnnotationStyle, AnnotationTool, LineWeight};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Toolbar state shared by every screen's overlay during one capture. Listeners refresh
/// each overlay's toolbar and cursor when something changes.
pub struct ToolState {
    tool: Cell<Option<AnnotationTool>>,
    color: Cell<AnnotationColor>,
    weight: Cell<LineWeight>,
    can_undo: Cell<bool>,
    listeners: RefCell<Vec<Rc<dyn Fn()>>>,
    on_style_changed: Box<dyn Fn(AnnotationColor, LineWeight)>,
}

impl ToolState {
    pub fn new(
        color: AnnotationColor,
        weight: LineWeight,
        on_style_changed: impl Fn(AnnotationColor, LineWeight) + 'static,
    ) -> Rc<Self> {
        Rc::new(Self {
            tool: Cell::new(None),
            color: Cell::new(color),
            weight: Cell::new(weight),
            can_undo: Cell::new(false),
            listeners: RefCell::new(Vec::new()),
            on_style_changed: Box::new(on_style_changed),
        })
    }

    pub fn tool(&self) -> Option<AnnotationTool> {
        self.tool.get()
    }

    pub fn color(&self) -> AnnotationColor {
        self.color.get()
    }

    pub fn weight(&self) -> LineWeight {
        self.weight.get()
    }

    pub fn can_undo(&self) -> bool {
        self.can_undo.get()
    }

    pub fn style(&self) -> AnnotationStyle {
        AnnotationStyle::new(self.color.get(), self.weight.get())
    }

    pub fn set_tool(&self, tool: Option<AnnotationTool>) {
        if self.tool.replace(tool) != tool {
            self.notify();
        }
    }

    /// Selecting the active tool again goes back to moving the selection.
    pub fn toggle_tool(&self, tool: AnnotationTool) {
        self.set_tool(if self.tool.get() == Some(tool) { None } else { Some(tool) });
    }

    pub fn set_color(&self, color: AnnotationColor) {
        self.color.set(color);
        (self.on_style_changed)(color, self.weight.get());
        self.notify();
    }

    pub fn cycle_weight(&self) {
        let weight = self.weight.get().next();
        self.weight.set(weight);
        (self.on_style_changed)(self.color.get(), weight);
        self.notify();
    }

    pub fn set_can_undo(&self, can_undo: bool) {
        if self.can_undo.replace(can_undo) != can_undo {
            self.notify();
        }
    }

    pub fn subscribe(&self, listener: impl Fn() + 'static) {
        self.listeners.borrow_mut().push(Rc::new(listener));
    }

    fn notify(&self) {
        let listeners = self.listeners.borrow().clone();
        for listener in listeners {
            listener();
        }
    }
}

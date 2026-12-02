//! A brief confirmation bubble ("Copied to Clipboard") that fades out on its own.

use gtk4::prelude::*;
use gtk4::{self as gtk, glib};
use std::cell::{Cell, RefCell};
use std::time::Duration;

#[derive(Default)]
pub struct Hud {
    window: RefCell<Option<gtk::Window>>,
}

const VISIBLE_FOR: Duration = Duration::from_millis(1100);
const FADE_STEPS: u32 = 10;
const FADE_STEP: Duration = Duration::from_millis(25);

impl Hud {
    pub fn show(&self, message: &str) {
        self.dismiss();
                let window = gtk::Window::new();
        window.set_decorated(false);
        window.set_resizable(false);
        window.set_focusable(false);
        window.set_can_target(false);
        window.set_title(Some("ShotMate"));
        window.add_css_class("shotmate-hud");

        let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        content.add_css_class("sm-hud");
        let icon = gtk::Image::from_icon_name("emblem-ok-symbolic");
        icon.set_pixel_size(16);
        content.append(&icon);
        content.append(&gtk::Label::new(Some(message)));
        window.set_child(Some(&content));
        window.present();
        *self.window.borrow_mut() = Some(window.clone());

        glib::timeout_add_local_once(VISIBLE_FOR, move || fade_out(window, FADE_STEPS, FADE_STEP));
    }

    pub fn dismiss(&self) {
        if let Some(window) = self.window.borrow_mut().take() {
            window.destroy();
        }
    }
}

fn fade_out(window: gtk::Window, steps: u32, step: Duration) {
    let remaining = Cell::new(steps);
    // A newer HUD (or `dismiss`) destroys this window, which ends the loop.
    glib::timeout_add_local(step, move || {
        if !window.is_visible() {
            return glib::ControlFlow::Break;
        }
        let left = remaining.get().saturating_sub(1);
        remaining.set(left);
        window.set_opacity(f64::from(left) / f64::from(steps));
        if left == 0 {
            window.destroy();
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

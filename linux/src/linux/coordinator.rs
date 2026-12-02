//! Runs one capture session from hotkey to clipboard. Each monitor gets its own overlay,
//! and the selection is confined to the monitor the drag starts on.

use super::app::AppState;
use super::draw::RenderedScreenshot;
use super::grab::{self, CaptureError, DesktopShot};
use super::overlay::Overlay;
use super::tool_state::ToolState;
use super::{alerts, clipboard, draw, saver};
use gtk4::prelude::*;
use gtk4::{self as gtk, gdk, gio, glib};
use shotmate::geometry::Rect;
use shotmate::layout::{self, SessionKind};
use shotmate::settings::AfterCaptureAction;
use std::cell::RefCell;
use std::rc::Rc;

/// What the user asked to do with the finished screenshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureOutput {
    /// The "After capture" default from settings (Enter / primary button).
    Primary,
    Copy,
    SaveAs,
}

#[derive(Default)]
struct Inner {
    capturing: bool,
    /// Identifies the in-flight capture so a late result from an abandoned one is dropped.
    generation: u64,
    overlays: Vec<Rc<Overlay>>,
    monitors_changed: Option<(gio::ListModel, glib::SignalHandlerId)>,
}

pub struct Coordinator {
    app: Rc<AppState>,
    inner: RefCell<Inner>,
}

fn monitors_of(display: &gdk::Display) -> Vec<(gdk::Monitor, Rect)> {
    let list = display.monitors();
    (0..list.n_items())
        .filter_map(|i| list.item(i).and_then(|o| o.downcast::<gdk::Monitor>().ok()))
        .map(|monitor| {
            let g = monitor.geometry();
            let rect = Rect::new(f64::from(g.x()), f64::from(g.y()), f64::from(g.width()), f64::from(g.height()));
            (monitor, rect)
        })
        .collect()
}

impl Coordinator {
    pub fn new(app: Rc<AppState>) -> Rc<Coordinator> {
        Rc::new(Coordinator { app, inner: RefCell::new(Inner::default()) })
    }

    pub fn primary_action(&self) -> AfterCaptureAction {
        self.app.settings.borrow().after_capture
    }

    pub fn start(self: &Rc<Self>) {
        let generation = {
            let mut inner = self.inner.borrow_mut();
            if inner.capturing {
                return;
            }
            inner.capturing = true;
            inner.generation += 1;
            inner.generation
        };
        self.app.hud.dismiss();

        let Some(display) = gdk::Display::default() else {
            self.close();
            return;
        };
        let monitors = monitors_of(&display);
        if monitors.is_empty() {
            self.close();
            alerts::show("ShotMate couldn't find any screens to capture.");
            return;
        }

        let wayland = self.app.session == SessionKind::Wayland;
        let this = self.clone();
        glib::spawn_future_local(async move {
            let result = grab::capture(wayland, &monitors).await;
            {
                let inner = this.inner.borrow();
                if inner.generation != generation || !inner.capturing {
                    return;
                }
            }
            match result {
                Ok(shot) => this.reveal(shot, monitors, &display),
                // Stay silent, like the macOS version: the capture simply didn't happen.
                Err(CaptureError::TimedOut) => this.close(),
                Err(error) => {
                    this.close();
                    alerts::show(&error.to_string());
                }
            }
        });
    }

    pub fn cancel(self: &Rc<Self>) {
        self.close();
    }

    /// Returns false when another display already holds annotations, so a stray
    /// drag on a second monitor can't discard the user's work.
    pub fn begin_selection(&self, overlay: &Rc<Overlay>) -> bool {
        let overlays = self.inner.borrow().overlays.clone();
        let others: Vec<&Rc<Overlay>> = overlays.iter().filter(|o| !Rc::ptr_eq(o, overlay)).collect();
        if others.iter().any(|o| o.has_annotations()) {
            return false;
        }
        for other in others.iter().filter(|o| o.has_selection()) {
            other.clear_selection();
        }
        true
    }

    pub fn finish(self: &Rc<Self>, output: CaptureOutput, from: &Rc<Overlay>) {
        let Some(screenshot) = from.render() else { return };
        let action = match output {
            CaptureOutput::Primary => self.app.settings.borrow().after_capture,
            CaptureOutput::Copy => AfterCaptureAction::Copy,
            CaptureOutput::SaveAs => {
                self.save_with_dialog(screenshot);
                return;
            }
        };

        // Copy before the overlays go away: on Wayland the clipboard needs our recent input focus.
        let settings = self.app.settings.borrow().clone();
        let outcome: Result<String, String> = match action {
            AfterCaptureAction::Copy => clipboard::copy(&screenshot).map(|()| "Copied to Clipboard".into()),
            AfterCaptureAction::Save => saver::save_to_default_location(&settings, &screenshot)
                .map(|path| format!("Saved to {}", folder_name(&path)))
                .map_err(|e| e.to_string()),
            AfterCaptureAction::CopyAndSave => clipboard::copy(&screenshot).and_then(|()| {
                saver::save_to_default_location(&settings, &screenshot).map(|_| "Copied and Saved".into()).map_err(|e| e.to_string())
            }),
        };
        self.close();
        match outcome {
            Ok(message) => self.app.hud.show(&message),
            Err(error) => alerts::show(&error),
        }
    }

    // MARK: - Private

    fn reveal(self: &Rc<Self>, shot: DesktopShot, monitors: Vec<(gdk::Monitor, Rect)>, display: &gdk::Display) {
        let app = self.app.clone();
        let settings = app.settings.borrow().clone();
        let tool_state = ToolState::new(settings.annotation_color, settings.line_weight, move |color, weight| {
            app.update_settings(|s| {
                s.annotation_color = color;
                s.line_weight = weight;
            });
        });

        let mut overlays = Vec::new();
        for (monitor, geometry) in &monitors {
            let Some(pixels) = layout::monitor_pixel_rect(geometry, &shot.desktop, shot.surface.width() as u32, shot.surface.height() as u32)
            else {
                continue;
            };
            let Some(image) = draw::crop_surface(&shot.surface, pixels) else { continue };
            let overlay = Overlay::new(monitor.clone(), *geometry, image, tool_state.clone(), Rc::downgrade(self));
            overlays.push((overlay, *geometry));
        }
        if overlays.is_empty() {
            self.close();
            alerts::show(&CaptureError::Failed("None of the screens could be read.".into()).to_string());
            return;
        }

        // Unplugging a monitor mid-capture would leave overlays misaligned.
        let weak = Rc::downgrade(self);
        let list = display.monitors();
        let handler = list.connect_items_changed(move |_, _, _, _| {
            if let Some(this) = weak.upgrade() {
                this.cancel();
            }
        });

        // The overlay under the pointer is presented last so it gets the keyboard focus.
        let key_index = shot
            .pointer
            .and_then(|p| overlays.iter().position(|(_, g)| g.contains(p)))
            .unwrap_or(0);
        {
            let mut inner = self.inner.borrow_mut();
            inner.overlays = overlays.iter().map(|(o, _)| o.clone()).collect();
            inner.monitors_changed = Some((list.upcast(), handler));
        }
        for (index, (overlay, _)) in overlays.iter().enumerate() {
            if index != key_index {
                overlay.show();
            }
        }
        overlays[key_index].0.show();
    }

    fn save_with_dialog(self: &Rc<Self>, screenshot: RenderedScreenshot) {
        let overlays = self.inner.borrow().overlays.clone();
        overlays.iter().for_each(|o| o.hide());

        let settings = self.app.settings.borrow().clone();
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("PNG image"));
        filter.add_mime_type("image/png");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);

        let dialog = gtk::FileDialog::builder()
            .title("Save Screenshot")
            .accept_label("Save")
            .modal(true)
            .initial_name(saver::default_file_name())
            .initial_folder(&gio::File::for_path(saver::default_directory(&settings)))
            .filters(&filters)
            .build();

        let this = self.clone();
        dialog.save(None::<&gtk::Window>, gio::Cancellable::NONE, move |result| match result {
            Ok(file) => {
                let Some(mut path) = file.path() else {
                    this.close();
                    alerts::show("ShotMate can only save to local folders.");
                    return;
                };
                if path.extension().is_none() {
                    path.set_extension("png");
                }
                let outcome = saver::write(&screenshot, &path);
                this.close();
                match outcome {
                    Ok(()) => {
                        if let Some(folder) = path.parent() {
                            let folder = folder.to_path_buf();
                            this.app.update_settings(|s| s.last_save_directory = Some(folder));
                        }
                        this.app.hud.show("Saved");
                    }
                    Err(error) => alerts::show(&error.to_string()),
                }
            }
            Err(error) if error.matches(gtk::DialogError::Dismissed) || error.matches(gio::IOErrorEnum::Cancelled) => {
                // Back to the capture, annotations intact.
                let overlays = this.inner.borrow().overlays.clone();
                overlays.iter().for_each(|o| o.show());
            }
            Err(error) => {
                this.close();
                alerts::show(&format!("ShotMate couldn't open the save dialog. {error}"));
            }
        });
    }

    fn close(&self) {
        let (overlays, handler) = {
            let mut inner = self.inner.borrow_mut();
            if !inner.capturing {
                return;
            }
            inner.capturing = false;
            inner.generation += 1;
            (std::mem::take(&mut inner.overlays), inner.monitors_changed.take())
        };
        if let Some((list, handler)) = handler {
            list.disconnect(handler);
        }
        for overlay in overlays {
            overlay.close();
        }
    }
}

fn folder_name(path: &std::path::Path) -> String {
    path.parent()
        .and_then(|p| p.file_name())
        .map_or_else(|| "disk".to_string(), |n| n.to_string_lossy().into_owned())
}

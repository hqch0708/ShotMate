//! The settings window: shortcut recorder, After Capture, Launch at Login.

use super::app::AppState;
use super::autostart;
use super::hotkey::{HotkeyError, HotkeyStatus};
use gtk4::prelude::*;
use gtk4::{self as gtk, gdk, glib};
use shotmate::settings::AfterCaptureAction;
use shotmate::shortcut::{self, KeyCombo, Modifiers, ShortcutValidation};
use std::cell::RefCell;
use std::rc::{Rc, Weak};

#[derive(Clone, Copy, PartialEq, Eq)]
enum MessageKind {
    Error,
    Warning,
    Info,
}

#[derive(Default)]
struct Recorder {
    recording: bool,
    live: Modifiers,
    message: Option<(MessageKind, String)>,
    autostart_error: Option<String>,
}

pub struct SettingsWindow {
    window: gtk::Window,
    state: Weak<AppState>,
    caps: gtk::Box,
    reset_button: gtk::Button,
    change_button: gtk::Button,
    message: gtk::Label,
    hotkey_status: gtk::Label,
    after_capture: gtk::DropDown,
    launch_switch: gtk::Switch,
    autostart_message: gtk::Label,
    recorder: RefCell<Recorder>,
}

fn dim_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_wrap(true);
    label.set_max_width_chars(46);
    label.set_xalign(0.0);
    label.add_css_class("dim-label");
    label.add_css_class("caption");
    label
}

fn row(title: &str, control: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let label = gtk::Label::new(Some(title));
    label.set_hexpand(true);
    label.set_xalign(0.0);
    row.append(&label);
    row.append(control);
    row
}

impl SettingsWindow {
    pub fn new(state: &Rc<AppState>) -> Rc<SettingsWindow> {
        let window = gtk::Window::builder()
            .title("ShotMate Settings")
            .resizable(false)
            .hide_on_close(true)
            .build();

        let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
        root.set_width_request(400);
        root.set_margin_top(18);
        root.set_margin_bottom(18);
        root.set_margin_start(20);
        root.set_margin_end(20);

        let caps = gtk::Box::new(gtk::Orientation::Horizontal, 3);
        caps.set_valign(gtk::Align::Center);
        root.append(&row("Shortcut", &caps));

        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        buttons.set_halign(gtk::Align::End);
        let reset_button = gtk::Button::with_label("Reset");
        let change_button = gtk::Button::with_label("Change Shortcut");
        for button in [&reset_button, &change_button] {
            button.add_css_class("flat");
            buttons.append(button);
        }
        root.append(&buttons);

        let message = gtk::Label::new(None);
        message.set_wrap(true);
        message.set_max_width_chars(46);
        message.set_xalign(0.0);
        root.append(&message);

        let hotkey_status = dim_label("");
        hotkey_status.set_selectable(true);
        hotkey_status.set_focusable(false);
        root.append(&hotkey_status);

        let titles: Vec<&str> = AfterCaptureAction::ALL.iter().map(|a| a.title()).collect();
        let after_capture = gtk::DropDown::from_strings(&titles);
        root.append(&row("After Capture", &after_capture));

        let launch_switch = gtk::Switch::new();
        launch_switch.set_valign(gtk::Align::Center);
        root.append(&row("Launch at Login", &launch_switch));
        let autostart_message = dim_label("");
        root.append(&autostart_message);

        let footer = dim_label("To capture from a terminal or a custom desktop shortcut, run: shotmate --capture");
        footer.set_selectable(true);
        footer.set_focusable(false);
        root.append(&footer);

        window.set_child(Some(&root));

        let this = Rc::new(SettingsWindow {
            window,
            state: Rc::downgrade(state),
            caps,
            reset_button,
            change_button,
            message,
            hotkey_status,
            after_capture,
            launch_switch,
            autostart_message,
            recorder: RefCell::new(Recorder::default()),
        });
        this.connect_signals();
        this.refresh();
        this
    }

    pub fn present(self: &Rc<Self>) {
        self.refresh();
        self.window.present();
    }

    fn connect_signals(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);

        self.change_button.connect_clicked({
            let weak = weak.clone();
            move |_| {
                if let Some(this) = weak.upgrade() {
                    if this.recorder.borrow().recording {
                        this.cancel_recording();
                    } else {
                        this.start_recording();
                    }
                }
            }
        });
        self.reset_button.connect_clicked({
            let weak = weak.clone();
            move |_| {
                if let Some(this) = weak.upgrade() {
                    this.cancel_recording();
                    this.apply(KeyCombo::default());
                }
            }
        });

        self.after_capture.connect_selected_notify({
            let weak = weak.clone();
            move |dropdown| {
                let (Some(this), Some(action)) = (weak.upgrade(), AfterCaptureAction::ALL.get(dropdown.selected() as usize)) else {
                    return;
                };
                if let Some(state) = this.state.upgrade() {
                    let action = *action;
                    state.update_settings(|s| s.after_capture = action);
                }
            }
        });

        self.launch_switch.connect_active_notify({
            let weak = weak.clone();
            move |switch| {
                let Some(this) = weak.upgrade() else { return };
                let wanted = switch.is_active();
                if autostart::is_enabled() == wanted {
                    return;
                }
                let result = autostart::set_enabled(wanted);
                this.recorder.borrow_mut().autostart_error = result.as_ref().err().map(|e| format!("Couldn't update Launch at Login: {e}"));
                if result.is_ok() {
                    if let Some(state) = this.state.upgrade() {
                        state.update_settings(|s| s.launch_at_login = wanted);
                    }
                }
                this.refresh();
            }
        });

        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed({
            let weak = weak.clone();
            move |controller, keyval, keycode, state| {
                let Some(this) = weak.upgrade() else { return glib::Propagation::Proceed };
                if !this.recorder.borrow().recording {
                    return glib::Propagation::Proceed;
                }
                let display = controller.widget().map(|w| w.display());
                this.record_key(display, keyval, keycode, modifiers_from(state));
                glib::Propagation::Stop
            }
        });
        keys.connect_modifiers({
            let weak = weak.clone();
            move |_, state| {
                if let Some(this) = weak.upgrade() {
                    let mut recorder = this.recorder.borrow_mut();
                    if recorder.recording {
                        recorder.live = modifiers_from(state);
                        drop(recorder);
                        this.refresh();
                    }
                }
                glib::Propagation::Proceed
            }
        });
        self.window.add_controller(keys);

        self.window.connect_hide({
            let weak = weak.clone();
            move |_| {
                if let Some(this) = weak.upgrade() {
                    this.cancel_recording();
                }
            }
        });

        if let Some(hotkeys) = self.state.upgrade().and_then(|s| s.hotkeys.borrow().clone()) {
            hotkeys.connect_status_changed(move || {
                if let Some(this) = weak.upgrade() {
                    this.refresh();
                }
            });
        }
    }

    // MARK: - Recording

    fn start_recording(self: &Rc<Self>) {
        let Some(state) = self.state.upgrade() else { return };
        {
            let mut recorder = self.recorder.borrow_mut();
            if recorder.recording {
                return;
            }
            recorder.recording = true;
            recorder.live = Modifiers::NONE;
            recorder.message = None;
        }
        state.recording_shortcut.set(true);
        if let Some(hotkeys) = state.hotkeys.borrow().as_ref() {
            hotkeys.unregister();
        }
        self.refresh();
    }

    fn stop_recording(&self) {
        {
            let mut recorder = self.recorder.borrow_mut();
            recorder.recording = false;
            recorder.live = Modifiers::NONE;
        }
        if let Some(state) = self.state.upgrade() {
            state.recording_shortcut.set(false);
        }
    }

    fn cancel_recording(self: &Rc<Self>) {
        if !self.recorder.borrow().recording {
            return;
        }
        self.stop_recording();
        self.restore_current_shortcut();
        self.refresh();
    }

    fn record_key(self: &Rc<Self>, display: Option<gdk::Display>, keyval: gdk::Key, keycode: u32, modifiers: Modifiers) {
        let name = base_key_name(display.as_ref(), keyval, keycode);
        if shortcut::is_modifier_key(&name) {
            return;
        }
        if name == "Escape" && modifiers.is_empty() {
            self.cancel_recording();
            return;
        }
        self.apply(KeyCombo::new(&name, modifiers));
    }

    fn apply(self: &Rc<Self>, combo: KeyCombo) {
        let validation = shortcut::validate(&combo);
        if let ShortcutValidation::Invalid(reason) = &validation {
            self.set_message(Some((MessageKind::Error, reason.clone())));
            return;
        }

        let this = self.clone();
        glib::spawn_future_local(async move {
            let Some(state) = this.state.upgrade() else { return };
            let hotkeys = state.hotkeys.borrow().clone();
            let result = match &hotkeys {
                Some(hotkeys) => hotkeys.register(&combo).await,
                None => Err(HotkeyError::Unavailable("Global shortcuts aren't available.".into())),
            };
            match result {
                Ok(()) => {
                    this.stop_recording();
                    state.update_settings(|s| s.shortcut = combo.clone());
                    let message = match validation {
                        ShortcutValidation::Warning(text) => Some((MessageKind::Warning, text)),
                        _ => None,
                    };
                    this.set_message(message);
                }
                Err(error) => {
                    let text = match error {
                        HotkeyError::Conflict => format!("Another app is already using {}. Try a different shortcut.", combo.display_string()),
                        HotkeyError::Unavailable(reason) | HotkeyError::Failed(reason) => reason,
                    };
                    this.set_message(Some((MessageKind::Error, text)));
                    if !this.recorder.borrow().recording {
                        this.restore_current_shortcut();
                    }
                }
            }
        });
    }

    fn restore_current_shortcut(self: &Rc<Self>) {
        let this = self.clone();
        glib::spawn_future_local(async move {
            let Some(state) = this.state.upgrade() else { return };
            let hotkeys = state.hotkeys.borrow().clone();
            let combo = state.settings.borrow().shortcut.clone();
            if let Some(hotkeys) = hotkeys {
                if hotkeys.register(&combo).await == Err(HotkeyError::Conflict) {
                    this.set_message(Some((
                        MessageKind::Error,
                        format!("{} is in use by another app. Choose a different shortcut.", combo.display_string()),
                    )));
                }
            }
        });
    }

    fn set_message(&self, message: Option<(MessageKind, String)>) {
        self.recorder.borrow_mut().message = message;
        self.refresh();
    }

    // MARK: - View

    pub fn refresh(&self) {
        let Some(state) = self.state.upgrade() else { return };
        let settings = state.settings.borrow().clone();
        let (recording, live, message, autostart_error) = {
            let r = self.recorder.borrow();
            (r.recording, r.live, r.message.clone(), r.autostart_error.clone())
        };

        while let Some(child) = self.caps.first_child() {
            self.caps.remove(&child);
        }
        if recording && live.is_empty() {
            let prompt = gtk::Label::new(Some("Press shortcut…"));
            prompt.add_css_class("accent");
            self.caps.append(&prompt);
        } else {
            let names: Vec<String> = if recording {
                live.names().into_iter().map(String::from).collect()
            } else {
                settings.shortcut.key_caps()
            };
            for name in names {
                let cap = gtk::Label::new(Some(&name));
                cap.add_css_class("sm-keycap");
                if recording {
                    cap.add_css_class("recording");
                }
                self.caps.append(&cap);
            }
        }

        let status = state.hotkeys.borrow().as_ref().map(|h| (h.status(), h.is_portal()));
        let unavailable = matches!(status, Some((HotkeyStatus::Unavailable(_), _)));
        self.change_button.set_label(if recording { "Cancel" } else { "Change Shortcut" });
        self.change_button.set_sensitive(!unavailable);
        self.reset_button.set_visible(settings.shortcut != KeyCombo::default() && !recording && !unavailable);

        match &message {
            Some((kind, text)) => {
                self.message.set_text(text);
                for (class, k) in [("sm-message-error", MessageKind::Error), ("sm-message-warning", MessageKind::Warning), ("sm-message-info", MessageKind::Info)] {
                    if *kind == k {
                        self.message.add_css_class(class);
                    } else {
                        self.message.remove_css_class(class);
                    }
                }
                self.message.set_visible(true);
            }
            None => self.message.set_visible(false),
        }

        let status_text = match status {
            Some((HotkeyStatus::Unavailable(reason), _)) => Some(reason),
            Some((HotkeyStatus::Active { detail: Some(detail) }, true)) => Some(format!(
                "Registered with your desktop as “{detail}”. Change it in your system's keyboard settings."
            )),
            Some((HotkeyStatus::Pending, true)) => Some("Waiting for your desktop to confirm the shortcut…".to_string()),
            _ => None,
        };
        match status_text {
            Some(text) => {
                self.hotkey_status.set_text(&text);
                self.hotkey_status.set_visible(true);
            }
            None => self.hotkey_status.set_visible(false),
        }

        if let Some(index) = AfterCaptureAction::ALL.iter().position(|a| *a == settings.after_capture) {
            if self.after_capture.selected() != index as u32 {
                self.after_capture.set_selected(index as u32);
            }
        }
        let enabled = autostart::is_enabled();
        if self.launch_switch.is_active() != enabled {
            self.launch_switch.set_active(enabled);
        }
        match autostart_error {
            Some(text) => {
                self.autostart_message.set_text(&text);
                self.autostart_message.set_visible(true);
            }
            None => self.autostart_message.set_visible(false),
        }
    }
}

fn modifiers_from(state: gdk::ModifierType) -> Modifiers {
    Modifiers {
        ctrl: state.contains(gdk::ModifierType::CONTROL_MASK),
        alt: state.contains(gdk::ModifierType::ALT_MASK),
        shift: state.contains(gdk::ModifierType::SHIFT_MASK),
        super_key: state.contains(gdk::ModifierType::SUPER_MASK),
    }
}

/// Name of the key as it sits unshifted on the keyboard, preferring a Latin layout so the
/// shortcut works regardless of the active input language.
fn base_key_name(display: Option<&gdk::Display>, keyval: gdk::Key, keycode: u32) -> String {
    let mut base = keyval.to_lower();
    if let Some(display) = display {
        for group in 0..4 {
            if let Some((key, _, _, _)) = display.translate_key(keycode, gdk::ModifierType::empty(), group) {
                if key.to_unicode().map_or(true, |c| c.is_ascii()) {
                    base = key;
                    break;
                }
            }
        }
    }
    base.name().map(|n| n.to_string()).unwrap_or_default()
}

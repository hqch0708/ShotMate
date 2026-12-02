use super::coordinator::Coordinator;
use super::hotkey::{HotkeyError, Hotkeys};
use super::hud::Hud;
use super::settings_window::SettingsWindow;
use super::tray::{self, TrayMessage};
use super::{alerts, autostart, APP_ID};
use gtk4::prelude::*;
use gtk4::{self as gtk, gdk, gio, glib};
use shotmate::annotation::AnnotationColor;
use shotmate::layout::{self, SessionKind};
use shotmate::settings::{self, Settings};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

/// Everything the app shares for its whole lifetime.
pub struct AppState {
    pub app: gtk::Application,
    pub session: SessionKind,
    pub settings: RefCell<Settings>,
    settings_path: Option<PathBuf>,
    pub hud: Hud,
    pub coordinator: RefCell<Option<Rc<Coordinator>>>,
    pub hotkeys: RefCell<Option<Rc<Hotkeys>>>,
    settings_window: RefCell<Option<Rc<SettingsWindow>>>,
    /// While the settings window records a new shortcut, pressing the old one must not capture.
    pub recording_shortcut: Cell<bool>,
    first_run: Cell<bool>,
    _hold: RefCell<Option<gio::ApplicationHoldGuard>>,
}

impl AppState {
    fn new(app: &gtk::Application) -> Rc<AppState> {
        let env = |name: &str| std::env::var(name).ok();
        let session = layout::detect_session(
            env("XDG_SESSION_TYPE").as_deref(),
            env("WAYLAND_DISPLAY").as_deref(),
            env("DISPLAY").as_deref(),
        );
        let settings_path = settings::settings_path(env("XDG_CONFIG_HOME").as_deref(), env("HOME").as_deref());

        let loaded = settings_path.as_deref().and_then(Settings::load);
        let first_run = loaded.is_none();
        let mut settings = loaded.unwrap_or_default();
        if first_run {
            // Launch at Login is on by default, like the macOS version.
            if settings.launch_at_login {
                let _ = autostart::set_enabled(true);
            }
        } else {
            // The user may have removed the autostart entry by hand.
            settings.launch_at_login = autostart::is_enabled();
        }

        let state = Rc::new(AppState {
            app: app.clone(),
            session,
            settings: RefCell::new(settings),
            settings_path,
            hud: Hud::default(),
            coordinator: RefCell::new(None),
            hotkeys: RefCell::new(None),
            settings_window: RefCell::new(None),
            recording_shortcut: Cell::new(false),
            first_run: Cell::new(first_run),
            _hold: RefCell::new(Some(app.hold())),
        });
        if first_run {
            state.persist();
        }
        state
    }

    pub fn update_settings(&self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings.borrow_mut());
        self.persist();
    }

    fn persist(&self) {
        let Some(path) = &self.settings_path else { return };
        if let Err(error) = self.settings.borrow().save(path) {
            eprintln!("shotmate: couldn't save settings to {}: {error}", path.display());
        }
    }

    pub fn capture(&self) {
        let coordinator = self.coordinator.borrow().clone();
        if let Some(coordinator) = coordinator {
            coordinator.start();
        }
    }

    pub fn show_settings(self: &Rc<Self>) {
        let existing = self.settings_window.borrow().clone();
        let window = existing.unwrap_or_else(|| {
            let window = SettingsWindow::new(self);
            *self.settings_window.borrow_mut() = Some(window.clone());
            window
        });
        window.present();
    }
}

fn load_css(display: &gdk::Display) {
    // Caret colors can't be set from code, so each annotation color gets a CSS class.
    let carets: String = AnnotationColor::ALL
        .iter()
        .map(|c| {
            let (r, g, b) = c.rgb8();
            format!("text.sm-caret-{} {{ caret-color: rgb({r}, {g}, {b}); }}\n", c.name())
        })
        .collect();
    let provider = gtk::CssProvider::new();
    provider.load_from_data(&format!("{}\n{carets}", include_str!("style.css")));
    gtk::style_context_add_provider_for_display(display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
}

fn startup(app: &gtk::Application) -> Option<Rc<AppState>> {
    let display = gdk::Display::default()?;
    load_css(&display);
    gtk::Window::set_default_icon_name(APP_ID);
    if cfg!(debug_assertions) {
        // Lets `cargo run` find the icon without installing the package.
        gtk::IconTheme::for_display(&display).add_search_path(concat!(env!("CARGO_MANIFEST_DIR"), "/data/icons"));
    }

    let state = AppState::new(app);
    *state.coordinator.borrow_mut() = Some(Coordinator::new(state.clone()));

    let weak = Rc::downgrade(&state);
    let hotkeys = Hotkeys::start(state.session, move || {
        if let Some(state) = weak.upgrade() {
            if !state.recording_shortcut.get() {
                state.capture();
            }
        }
    });
    *state.hotkeys.borrow_mut() = Some(hotkeys.clone());

    let combo = state.settings.borrow().shortcut.clone();
    glib::spawn_future_local(async move {
        if let Err(HotkeyError::Conflict) = hotkeys.register(&combo).await {
            alerts::show_titled(
                "Shortcut unavailable",
                &format!(
                    "Another app is already using {}. Run `shotmate --settings` to choose a different shortcut.",
                    combo.display_string()
                ),
            );
        }
    });

    let (sender, receiver) = async_channel::unbounded();
    tray::spawn(sender);
    let weak = Rc::downgrade(&state);
    glib::spawn_future_local(async move {
        while let Ok(message) = receiver.recv().await {
            let Some(state) = weak.upgrade() else { break };
            match message {
                TrayMessage::Capture => state.capture(),
                TrayMessage::Settings => state.show_settings(),
                TrayMessage::Quit => state.app.quit(),
            }
        }
    });

    Some(state)
}

pub fn run() -> glib::ExitCode {
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("shotmate {}", env!("CARGO_PKG_VERSION"));
        return glib::ExitCode::SUCCESS;
    }

    let app = gtk::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let no_short = glib::Char::from(0u8);
    app.add_main_option("capture", no_short, glib::OptionFlags::NONE, glib::OptionArg::None, "Start a capture in the running ShotMate", None);
    app.add_main_option("settings", no_short, glib::OptionFlags::NONE, glib::OptionArg::None, "Open the settings window", None);
    app.add_main_option("quit", no_short, glib::OptionFlags::NONE, glib::OptionArg::None, "Quit the running ShotMate", None);

    let state: Rc<RefCell<Option<Rc<AppState>>>> = Rc::default();
    app.connect_startup({
        let state = state.clone();
        move |app| *state.borrow_mut() = startup(app)
    });
    app.connect_command_line({
        let state = state.clone();
        move |app, command_line| {
            let options = command_line.options_dict();
            if options.contains("quit") {
                app.quit();
                return 0;
            }
            let Some(state) = state.borrow().clone() else {
                eprintln!("shotmate: no display available");
                return 1;
            };
            let wants_capture = options.contains("capture");
            let wants_settings = options.contains("settings");
            if wants_capture {
                state.capture();
            }
            // Launching the app again (from the launcher) or the very first run shows the
            // settings, since there's no window otherwise.
            let first_run = state.first_run.replace(false);
            if wants_settings || (!wants_capture && (command_line.is_remote() || first_run)) {
                state.show_settings();
            }
            0
        }
    });
    app.run()
}

//! Global shortcut backends: `XGrabKey` through x11rb on X11, the xdg-desktop-portal
//! GlobalShortcuts interface on Wayland.

use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use ashpd::desktop::Session;
use futures_util::StreamExt;
use gtk4::glib::{self, translate::IntoGlib};
use gtk4::gdk;
use shotmate::layout::SessionKind;
use shotmate::shortcut::KeyCombo;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, GrabMode, Mapping, ModMask};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

const SHORTCUT_ID: &str = "capture";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyError {
    /// Another client already owns this combination.
    Conflict,
    /// No usable backend on this desktop; the text explains what to do instead.
    Unavailable(String),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyStatus {
    /// Backend is still starting.
    Pending,
    /// Shortcut is live. `detail` is the trigger the system reports, when it can differ from ours.
    Active { detail: Option<String> },
    Unavailable(String),
}

pub struct Hotkeys {
    kind: SessionKind,
    x11: RefCell<Option<Arc<X11Grabber>>>,
    portal: RefCell<Option<PortalSession>>,
    status: RefCell<HotkeyStatus>,
    on_status_changed: RefCell<Vec<Rc<dyn Fn()>>>,
}

impl Hotkeys {
    /// Starts the backend for this session. `on_trigger` runs on the GTK main loop.
    pub fn start(kind: SessionKind, on_trigger: impl Fn() + 'static) -> Rc<Hotkeys> {
        let hotkeys = Rc::new(Hotkeys {
            kind,
            x11: RefCell::new(None),
            portal: RefCell::new(None),
            status: RefCell::new(HotkeyStatus::Pending),
            on_status_changed: RefCell::new(Vec::new()),
        });
        let on_trigger: Rc<dyn Fn()> = Rc::new(on_trigger);

        match kind {
            SessionKind::Wayland => {
                let this = hotkeys.clone();
                glib::spawn_future_local(async move {
                    match PortalSession::open(on_trigger).await {
                        Ok(session) => {
                            *this.portal.borrow_mut() = Some(session);
                            this.set_status(HotkeyStatus::Pending);
                        }
                        Err(reason) => this.set_status(HotkeyStatus::Unavailable(reason)),
                    }
                });
            }
            SessionKind::X11 | SessionKind::Unknown => {
                let (sender, receiver) = async_channel::unbounded::<()>();
                match X11Grabber::connect(sender) {
                    Ok(grabber) => {
                        *hotkeys.x11.borrow_mut() = Some(grabber);
                        glib::spawn_future_local(async move {
                            while receiver.recv().await.is_ok() {
                                on_trigger();
                            }
                        });
                    }
                    Err(reason) => hotkeys.set_status(HotkeyStatus::Unavailable(reason)),
                }
            }
        }
        hotkeys
    }

    pub fn status(&self) -> HotkeyStatus {
        self.status.borrow().clone()
    }

    pub fn connect_status_changed(&self, f: impl Fn() + 'static) {
        self.on_status_changed.borrow_mut().push(Rc::new(f));
    }

    fn set_status(&self, status: HotkeyStatus) {
        *self.status.borrow_mut() = status;
        let listeners = self.on_status_changed.borrow().clone();
        for listener in listeners {
            listener();
        }
    }

    /// Whether the compositor, not ShotMate, has the final say over the key combination.
    pub fn is_portal(&self) -> bool {
        self.kind == SessionKind::Wayland
    }

    /// Makes `combo` the global capture shortcut, replacing the previous one.
    pub async fn register(&self, combo: &KeyCombo) -> Result<(), HotkeyError> {
        let result = match self.kind {
            SessionKind::Wayland => self.register_portal(combo).await,
            _ => self.register_x11(combo),
        };
        match &result {
            Ok(detail) => self.set_status(HotkeyStatus::Active { detail: detail.clone() }),
            Err(HotkeyError::Unavailable(reason)) => self.set_status(HotkeyStatus::Unavailable(reason.clone())),
            Err(_) => {}
        }
        result.map(|_| ())
    }

    /// Releases the shortcut so its keys reach the recorder instead.
    pub fn unregister(&self) {
        if let Some(grabber) = self.x11.borrow().as_ref() {
            grabber.ungrab();
        }
    }

    fn register_x11(&self, combo: &KeyCombo) -> Result<Option<String>, HotkeyError> {
        let grabber = self.x11.borrow().clone().ok_or_else(|| {
            HotkeyError::Unavailable("Couldn't connect to the X server to register the shortcut.".into())
        })?;
        let keysym = gdk::Key::from_name(&combo.key)
            .map(|key| key.into_glib())
            .ok_or_else(|| HotkeyError::Failed(format!("Unknown key “{}”.", combo.key)))?;
        let modifiers = combo.modifiers;
        let mut mask = ModMask::from(0u16);
        if modifiers.shift {
            mask |= ModMask::SHIFT;
        }
        if modifiers.ctrl {
            mask |= ModMask::CONTROL;
        }
        if modifiers.alt {
            mask |= ModMask::M1;
        }
        if modifiers.super_key {
            mask |= ModMask::M4;
        }
        grabber.grab(keysym, u16::from(mask))?;
        Ok(None)
    }

    async fn register_portal(&self, combo: &KeyCombo) -> Result<Option<String>, HotkeyError> {
        // The portal session opens in the background at startup; give it a moment.
        for _ in 0..100 {
            let session = self.portal.borrow().clone();
            if let Some(session) = session {
                return session.bind(combo).await;
            }
            if let HotkeyStatus::Unavailable(reason) = self.status() {
                return Err(HotkeyError::Unavailable(reason));
            }
            glib::timeout_future(std::time::Duration::from_millis(100)).await;
        }
        Err(HotkeyError::Unavailable("The desktop's shortcut service isn't responding.".into()))
    }
}

// MARK: - X11

/// Lock modifiers that must not stop the shortcut from working: Caps Lock and Num Lock.
const LOCK_MASK: u16 = 1 << 1;
const NUM_LOCK_MASK: u16 = 1 << 4;

struct Grab {
    keysym: u32,
    modifiers: u16,
    keycode: u8,
}

pub struct X11Grabber {
    conn: RustConnection,
    root: u32,
    current: Mutex<Option<Grab>>,
}

impl X11Grabber {
    fn connect(trigger: async_channel::Sender<()>) -> Result<Arc<X11Grabber>, String> {
        let (conn, screen_num) = x11rb::connect(None).map_err(|e| format!("Couldn't connect to the X server: {e}"))?;
        let root = conn.setup().roots[screen_num].root;
        let grabber = Arc::new(X11Grabber { conn, root, current: Mutex::new(None) });

        let worker = grabber.clone();
        std::thread::Builder::new()
            .name("shotmate-hotkey".into())
            .spawn(move || worker.event_loop(trigger))
            .map_err(|e| e.to_string())?;
        Ok(grabber)
    }

    fn event_loop(&self, trigger: async_channel::Sender<()>) {
        loop {
            match self.conn.wait_for_event() {
                Ok(Event::KeyPress(event)) => {
                    let matches = self.current.lock().ok().is_some_and(|current| {
                        current.as_ref().is_some_and(|g| {
                            g.keycode == event.detail && u16::from(event.state) & !(LOCK_MASK | NUM_LOCK_MASK) == g.modifiers
                        })
                    });
                    if matches && trigger.send_blocking(()).is_err() {
                        return;
                    }
                }
                Ok(Event::MappingNotify(event)) if event.request == Mapping::KEYBOARD => {
                    // The keyboard layout changed, so the key may now live on another keycode.
                    let wanted = self.current.lock().ok().and_then(|c| c.as_ref().map(|g| (g.keysym, g.modifiers)));
                    if let Some((keysym, modifiers)) = wanted {
                        let _ = self.grab(keysym, modifiers);
                    }
                }
                Ok(_) => {}
                Err(_) => return,
            }
        }
    }

    fn keycode_for(&self, keysym: u32) -> Result<u8, HotkeyError> {
        let setup = self.conn.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let mapping = self
            .conn
            .get_keyboard_mapping(min, max - min + 1)
            .map_err(|e| HotkeyError::Failed(e.to_string()))?
            .reply()
            .map_err(|e| HotkeyError::Failed(e.to_string()))?;
        let per_keycode = usize::from(mapping.keysyms_per_keycode).max(1);
        // Only the unshifted and shifted columns of the first group.
        mapping
            .keysyms
            .chunks(per_keycode)
            .position(|row| row.iter().take(2).any(|&s| s == keysym))
            .map(|index| min + index as u8)
            .ok_or_else(|| HotkeyError::Failed("That key isn't on the keyboard.".into()))
    }

    fn grab(&self, keysym: u32, modifiers: u16) -> Result<(), HotkeyError> {
        self.ungrab();
        let keycode = self.keycode_for(keysym)?;
        let mut grabbed: Vec<u16> = Vec::new();
        for locks in [0, LOCK_MASK, NUM_LOCK_MASK, LOCK_MASK | NUM_LOCK_MASK] {
            let request = self
                .conn
                .grab_key(true, self.root, ModMask::from(modifiers | locks), keycode, GrabMode::ASYNC, GrabMode::ASYNC)
                .map_err(|e| HotkeyError::Failed(e.to_string()))?;
            // BadAccess means another client holds this combination.
            if request.check().is_err() {
                for done in grabbed {
                    let _ = self.conn.ungrab_key(keycode, self.root, ModMask::from(modifiers | done));
                }
                let _ = self.conn.flush();
                return Err(HotkeyError::Conflict);
            }
            grabbed.push(locks);
        }
        if let Ok(mut current) = self.current.lock() {
            *current = Some(Grab { keysym, modifiers, keycode });
        }
        Ok(())
    }

    fn ungrab(&self) {
        let previous = self.current.lock().ok().and_then(|mut c| c.take());
        if let Some(grab) = previous {
            for locks in [0, LOCK_MASK, NUM_LOCK_MASK, LOCK_MASK | NUM_LOCK_MASK] {
                let _ = self.conn.ungrab_key(grab.keycode, self.root, ModMask::from(grab.modifiers | locks));
            }
            let _ = self.conn.flush();
        }
    }
}

// MARK: - Wayland (xdg-desktop-portal GlobalShortcuts)

#[derive(Clone)]
struct PortalSession {
    shortcuts: Rc<GlobalShortcuts<'static>>,
    session: Rc<Session<'static, GlobalShortcuts<'static>>>,
}

impl PortalSession {
    async fn open(on_trigger: Rc<dyn Fn()>) -> Result<PortalSession, String> {
        const UNSUPPORTED: &str = "Your desktop doesn't let apps register global shortcuts (GNOME 47 and older, \
            including Ubuntu 24.04). Add a custom shortcut in Settings › Keyboard › Keyboard Shortcuts › \
            Custom Shortcuts that runs: shotmate --capture";

        // Lets the portal identify us as the app behind io.github.shimentosh.ShotMate.desktop.
        if let Ok(app_id) = ashpd::AppID::try_from(crate::linux::APP_ID) {
            let _ = ashpd::register_host_app(app_id).await;
        }

        let shortcuts = GlobalShortcuts::new().await.map_err(|_| UNSUPPORTED.to_string())?;
        let session = shortcuts.create_session().await.map_err(|_| UNSUPPORTED.to_string())?;
        let mut activations = shortcuts
            .receive_activated()
            .await
            .map_err(|e| format!("Couldn't listen for the global shortcut: {e}"))?;
        glib::spawn_future_local(async move {
            while let Some(activation) = activations.next().await {
                if activation.shortcut_id() == SHORTCUT_ID {
                    on_trigger();
                }
            }
        });
        Ok(PortalSession { shortcuts: Rc::new(shortcuts), session: Rc::new(session) })
    }

    /// Asks the desktop to bind `combo`. GNOME shows a confirmation dialog the first time,
    /// and the user's choice there has the final say, so the trigger it reports is returned.
    async fn bind(&self, combo: &KeyCombo) -> Result<Option<String>, HotkeyError> {
        let trigger = combo.portal_trigger();
        let shortcut = NewShortcut::new(SHORTCUT_ID, "Capture a screenshot").preferred_trigger(trigger.as_str());
        let request = self
            .shortcuts
            .bind_shortcuts(&self.session, &[shortcut], None)
            .await
            .map_err(|e| HotkeyError::Failed(e.to_string()))?;
        let bound = request.response().map_err(|e| match e {
            ashpd::Error::Response(_) => HotkeyError::Unavailable("The shortcut was declined in the system dialog.".into()),
            other => HotkeyError::Failed(other.to_string()),
        })?;
        Ok(bound
            .shortcuts()
            .iter()
            .find(|s| s.id() == SHORTCUT_ID)
            .map(|s| s.trigger_description().to_string())
            .filter(|description| !description.is_empty()))
    }
}

//! The global shortcut model and its validation, mirroring `KeyCombo.swift` and
//! `ShortcutValidator.swift`. Keys are stored by X11/XKB keysym name (the names GDK and
//! the xdg-desktop-portal shortcut spec use), so nothing here depends on a toolkit.

use serde::de::Deserializer;
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_key: bool,
}

impl Modifiers {
    pub const NONE: Modifiers = Modifiers { ctrl: false, alt: false, shift: false, super_key: false };
    pub const CTRL: Modifiers = Modifiers { ctrl: true, ..Self::NONE };
    pub const ALT: Modifiers = Modifiers { alt: true, ..Self::NONE };
    pub const SHIFT: Modifiers = Modifiers { shift: true, ..Self::NONE };
    pub const SUPER: Modifiers = Modifiers { super_key: true, ..Self::NONE };
    pub const CTRL_SHIFT: Modifiers = Modifiers { ctrl: true, shift: true, ..Self::NONE };

    pub fn is_empty(self) -> bool {
        self == Self::NONE
    }

    /// Display names in canonical order: Ctrl, Alt, Shift, Super.
    pub fn names(self) -> Vec<&'static str> {
        let mut names = Vec::new();
        if self.ctrl {
            names.push("Ctrl");
        }
        if self.alt {
            names.push("Alt");
        }
        if self.shift {
            names.push("Shift");
        }
        if self.super_key {
            names.push("Super");
        }
        names
    }

    fn from_names<S: AsRef<str>>(names: &[S]) -> Modifiers {
        let mut m = Modifiers::NONE;
        for name in names {
            match name.as_ref().to_ascii_lowercase().as_str() {
                "ctrl" | "control" => m.ctrl = true,
                "alt" => m.alt = true,
                "shift" => m.shift = true,
                "super" | "logo" | "meta" => m.super_key = true,
                _ => {}
            }
        }
        m
    }
}

impl Serialize for Modifiers {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let names: Vec<String> = self.names().into_iter().map(|n| n.to_ascii_lowercase()).collect();
        names.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Modifiers {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let names = Vec::<String>::deserialize(deserializer)?;
        Ok(Modifiers::from_names(&names))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyCombo {
    /// Keysym name of the unshifted key, e.g. `a`, `F5`, `Print`, `space`.
    pub key: String,
    pub modifiers: Modifiers,
}

/// Ctrl+Shift+A. Ctrl+Shift+S, the macOS default's twin, is "Save As" in most Linux apps,
/// and a global grab would steal it from all of them.
pub const DEFAULT_KEY: &str = "a";

impl Default for KeyCombo {
    fn default() -> Self {
        KeyCombo::new(DEFAULT_KEY, Modifiers::CTRL_SHIFT)
    }
}

const MODIFIER_KEYS: &[&str] = &[
    "Shift_L", "Shift_R", "Control_L", "Control_R", "Alt_L", "Alt_R", "Meta_L", "Meta_R", "Super_L", "Super_R",
    "Hyper_L", "Hyper_R", "Caps_Lock", "Shift_Lock", "Num_Lock", "Scroll_Lock", "ISO_Level3_Shift",
    "ISO_Level5_Shift", "Mode_switch",
];

pub fn is_modifier_key(name: &str) -> bool {
    MODIFIER_KEYS.contains(&name)
}

impl KeyCombo {
    pub fn new(key: &str, modifiers: Modifiers) -> Self {
        let key = if key.chars().count() == 1 { key.to_lowercase() } else { key.to_string() };
        Self { key, modifiers }
    }

    pub fn is_function_key(&self) -> bool {
        function_key_number(&self.key).is_some()
    }

    /// Keys that are fine without Ctrl/Alt/Super: F1–F24 and Print.
    pub fn is_standalone_key(&self) -> bool {
        self.is_function_key() || self.key == "Print"
    }

    /// Text for a key cap, e.g. `A`, `F5`, `Space`, `←`.
    pub fn key_symbol(&self) -> String {
        let key = self.key.as_str();
        let named = match key {
            "Return" | "KP_Enter" => "Enter",
            "space" => "Space",
            "Tab" | "ISO_Left_Tab" => "Tab",
            "BackSpace" => "Backspace",
            "Delete" | "KP_Delete" => "Delete",
            "Escape" => "Esc",
            "Left" => "←",
            "Right" => "→",
            "Up" => "↑",
            "Down" => "↓",
            "Page_Up" => "Page Up",
            "Page_Down" => "Page Down",
            "Print" => "PrtSc",
            "grave" => "`",
            "minus" => "-",
            "equal" => "=",
            "comma" => ",",
            "period" => ".",
            "slash" => "/",
            "backslash" => "\\",
            "semicolon" => ";",
            "apostrophe" => "'",
            "bracketleft" => "[",
            "bracketright" => "]",
            _ => "",
        };
        if !named.is_empty() {
            return named.to_string();
        }
        if key.chars().count() == 1 {
            return key.to_uppercase();
        }
        key.to_string()
    }

    pub fn key_caps(&self) -> Vec<String> {
        let mut caps: Vec<String> = self.modifiers.names().into_iter().map(String::from).collect();
        caps.push(self.key_symbol());
        caps
    }

    pub fn display_string(&self) -> String {
        self.key_caps().join("+")
    }

    /// Trigger string in the xdg-desktop-portal GlobalShortcuts format, e.g. `CTRL+SHIFT+a`.
    pub fn portal_trigger(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if self.modifiers.ctrl {
            parts.push("CTRL");
        }
        if self.modifiers.alt {
            parts.push("ALT");
        }
        if self.modifiers.shift {
            parts.push("SHIFT");
        }
        if self.modifiers.super_key {
            parts.push("LOGO");
        }
        parts.push(&self.key);
        parts.join("+")
    }
}

fn function_key_number(name: &str) -> Option<u32> {
    let number: u32 = name.strip_prefix('F')?.parse().ok()?;
    (1..=24).contains(&number).then_some(number)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShortcutValidation {
    Ok,
    /// Usable, but the desktop may intercept it first.
    Warning(String),
    Invalid(String),
}

/// Plain Ctrl shortcuts that nearly every app relies on.
const RESERVED_CTRL_KEYS: &[&str] = &["c", "v", "x", "z", "a", "s", "o", "n", "p", "f", "w", "t", "q"];

/// Rejects shortcuts that would break normal typing or standard app commands, and flags
/// ones that collide with GNOME's own keyboard shortcuts.
pub fn validate(combo: &KeyCombo) -> ShortcutValidation {
    use ShortcutValidation::{Invalid, Warning};
    let m = combo.modifiers;
    let key = combo.key.as_str();
    let shown = combo.display_string();

    if is_modifier_key(key) {
        return Invalid("Press a key together with the modifiers.".into());
    }
    if key == "Escape" {
        return Invalid("Escape is used to cancel a capture. Choose a different key.".into());
    }
    if !(m.ctrl || m.alt || m.super_key) && !combo.is_standalone_key() {
        return Invalid("Include Ctrl, Alt or Super so the shortcut doesn't get in the way of typing.".into());
    }
    if m == Modifiers::CTRL && RESERVED_CTRL_KEYS.contains(&key) {
        return Invalid(format!("{shown} is a standard shortcut used by most apps. Choose a different one."));
    }
    if reserved_by_desktop(combo) {
        return Invalid(format!("{shown} is reserved by the desktop. Choose a different one."));
    }
    if let Some(feature) = system_feature(combo) {
        return Warning(format!(
            "GNOME also uses {shown} for {feature}. Change or turn it off in Settings › Keyboard › Keyboard Shortcuts so ShotMate receives it."
        ));
    }
    ShortcutValidation::Ok
}

fn reserved_by_desktop(combo: &KeyCombo) -> bool {
    let m = combo.modifiers;
    let key = combo.key.as_str();
    let tab = matches!(key, "Tab" | "ISO_Left_Tab");
    (m.alt && key == "F4")
        || (m.alt && tab && !m.super_key)
        || (m.super_key && (tab || key == "space" || key == "l"))
        || (m.ctrl && m.alt && matches!(key, "Delete" | "BackSpace"))
}

fn system_feature(combo: &KeyCombo) -> Option<&'static str> {
    let m = combo.modifiers;
    let key = combo.key.as_str();

    if key == "Print" && !m.super_key {
        return Some(match (m.ctrl, m.alt, m.shift) {
            (false, false, false) => "screenshots",
            (false, false, true) => "area screenshots",
            (false, true, false) => "window screenshots",
            (true, false, false) => "copying a screenshot to the clipboard",
            _ => "screenshots",
        });
    }
    if m == Modifiers::SUPER {
        match key {
            "d" => return Some("showing the desktop"),
            "v" | "m" => return Some("the notification list"),
            "a" => return Some("the app grid"),
            "s" => return Some("quick settings"),
            "Left" | "Right" | "Up" | "Down" => return Some("window tiling"),
            _ => {}
        }
    }
    if m == (Modifiers { ctrl: true, alt: true, ..Modifiers::NONE }) {
        match key {
            "t" => return Some("opening a terminal"),
            "Left" | "Right" | "Up" | "Down" => return Some("switching workspaces"),
            _ => {}
        }
    }
    if m == Modifiers::ALT && key == "F2" {
        return Some("the run dialog");
    }
    if m == Modifiers::ALT && key == "space" {
        return Some("the window menu");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn combo(key: &str, ctrl: bool, alt: bool, shift: bool, sup: bool) -> KeyCombo {
        KeyCombo::new(key, Modifiers { ctrl, alt, shift, super_key: sup })
    }

    fn is_invalid(c: &KeyCombo) -> bool {
        matches!(validate(c), ShortcutValidation::Invalid(_))
    }

    #[test]
    fn default_is_valid_and_displays_nicely() {
        let c = KeyCombo::default();
        assert_eq!(validate(&c), ShortcutValidation::Ok);
        assert_eq!(c.display_string(), "Ctrl+Shift+A");
        assert_eq!(c.key_caps(), vec!["Ctrl", "Shift", "A"]);
        assert_eq!(c.portal_trigger(), "CTRL+SHIFT+a");
    }

    #[test]
    fn rejects_modifier_only_and_escape() {
        assert!(is_invalid(&combo("Shift_L", true, false, true, false)));
        assert!(is_invalid(&combo("Control_R", true, false, false, false)));
        assert!(is_invalid(&combo("Escape", true, false, false, false)));
        assert!(is_invalid(&combo("Escape", false, false, false, false)));
    }

    #[test]
    fn plain_and_shift_only_keys_need_a_real_modifier_unless_function_or_print() {
        assert!(is_invalid(&combo("a", false, false, false, false)));
        assert!(is_invalid(&combo("a", false, false, true, false)));
        assert_eq!(validate(&combo("F5", false, false, false, false)), ShortcutValidation::Ok);
        assert_eq!(validate(&combo("F24", false, false, true, false)), ShortcutValidation::Ok);
        assert!(is_invalid(&combo("F25", false, false, false, false)));
        assert!(is_invalid(&combo("Fx", false, false, false, false)));
    }

    #[test]
    fn plain_ctrl_standard_shortcuts_are_reserved() {
        for key in ["c", "v", "x", "z", "a", "s", "o", "n", "p", "f", "w", "t", "q"] {
            assert!(is_invalid(&combo(key, true, false, false, false)), "Ctrl+{key}");
        }
        assert_eq!(validate(&combo("e", true, false, false, false)), ShortcutValidation::Ok);
        // Adding another modifier makes it a different, usable shortcut.
        assert_eq!(validate(&combo("s", true, false, true, false)), ShortcutValidation::Ok);
        assert_eq!(validate(&combo("a", true, true, false, false)), ShortcutValidation::Ok);
    }

    #[test]
    fn desktop_reserved_combos_are_rejected() {
        assert!(is_invalid(&combo("F4", false, true, false, false)));
        assert!(is_invalid(&combo("Tab", false, true, false, false)));
        assert!(is_invalid(&combo("ISO_Left_Tab", false, true, true, false)));
        assert!(is_invalid(&combo("l", false, false, false, true)));
        assert!(is_invalid(&combo("Tab", false, false, false, true)));
        assert!(is_invalid(&combo("space", false, false, false, true)));
        assert!(is_invalid(&combo("Delete", true, true, false, false)));
    }

    #[test]
    fn gnome_screenshot_keys_warn() {
        for (ctrl, alt, shift) in [(false, false, false), (true, false, false), (false, false, true), (false, true, false)] {
            let c = combo("Print", ctrl, alt, shift, false);
            assert!(matches!(validate(&c), ShortcutValidation::Warning(_)), "{c:?}");
        }
        assert!(matches!(validate(&combo("t", true, true, false, false)), ShortcutValidation::Warning(_)));
        assert!(matches!(validate(&combo("d", false, false, false, true)), ShortcutValidation::Warning(_)));
        assert_eq!(validate(&combo("d", false, false, true, true)), ShortcutValidation::Ok);
    }

    #[test]
    fn key_symbols_and_portal_triggers() {
        assert_eq!(combo("space", true, true, false, false).display_string(), "Ctrl+Alt+Space");
        assert_eq!(combo("Print", false, false, true, false).display_string(), "Shift+PrtSc");
        assert_eq!(combo("F12", false, false, false, true).display_string(), "Super+F12");
        assert_eq!(combo("F12", false, false, false, true).portal_trigger(), "LOGO+F12");
        assert_eq!(combo("A", true, false, false, false).key, "a");
    }

    #[test]
    fn serde_round_trip_uses_readable_modifier_names() {
        let c = KeyCombo::new("F5", Modifiers { ctrl: true, alt: false, shift: true, super_key: true });
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(json, r#"{"key":"F5","modifiers":["ctrl","shift","super"]}"#);
        assert_eq!(serde_json::from_str::<KeyCombo>(&json).unwrap(), c);
    }
}

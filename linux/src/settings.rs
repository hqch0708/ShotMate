//! User preferences, persisted as JSON in `$XDG_CONFIG_HOME/shotmate/settings.json`.

use crate::annotation::{AnnotationColor, LineWeight};
use crate::shortcut::{self, KeyCombo, ShortcutValidation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfterCaptureAction {
    Copy,
    Save,
    CopyAndSave,
}

impl AfterCaptureAction {
    pub const ALL: [AfterCaptureAction; 3] = [Self::Copy, Self::Save, Self::CopyAndSave];

    pub fn title(self) -> &'static str {
        match self {
            Self::Copy => "Copy to Clipboard",
            Self::Save => "Save to File",
            Self::CopyAndSave => "Copy + Save",
        }
    }

    pub fn button_title(self) -> &'static str {
        match self {
            Self::Copy => "Copy",
            Self::Save => "Save",
            Self::CopyAndSave => "Copy & Save",
        }
    }

    /// Freedesktop symbolic icon for the toolbar's primary button.
    pub fn button_icon(self) -> &'static str {
        match self {
            Self::Copy | Self::CopyAndSave => "edit-copy-symbolic",
            Self::Save => "document-save-symbolic",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub shortcut: KeyCombo,
    pub after_capture: AfterCaptureAction,
    pub launch_at_login: bool,
    pub annotation_color: AnnotationColor,
    pub line_weight: LineWeight,
    pub last_save_directory: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            shortcut: KeyCombo::default(),
            after_capture: AfterCaptureAction::Copy,
            launch_at_login: true,
            annotation_color: AnnotationColor::Red,
            line_weight: LineWeight::Medium,
            last_save_directory: None,
        }
    }
}

impl Settings {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings are always serializable")
    }

    /// Parses settings field by field, so one bad or unknown value (a hand-edited file, or
    /// a file from a newer version) falls back to its default instead of losing the rest.
    pub fn from_json(text: &str) -> Settings {
        let mut settings = Settings::default();
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(text) else {
            return settings;
        };
        fn field<T: serde::de::DeserializeOwned>(map: &serde_json::Map<String, Value>, key: &str) -> Option<T> {
            serde_json::from_value(map.get(key)?.clone()).ok()
        }
        if let Some(combo) = field::<KeyCombo>(&map, "shortcut") {
            if !matches!(shortcut::validate(&combo), ShortcutValidation::Invalid(_)) {
                settings.shortcut = combo;
            }
        }
        settings.after_capture = field(&map, "after_capture").unwrap_or(settings.after_capture);
        settings.launch_at_login = field(&map, "launch_at_login").unwrap_or(settings.launch_at_login);
        settings.annotation_color = field(&map, "annotation_color").unwrap_or(settings.annotation_color);
        settings.line_weight = field(&map, "line_weight").unwrap_or(settings.line_weight);
        settings.last_save_directory = field(&map, "last_save_directory").unwrap_or(None);
        settings
    }

    /// `None` when the file doesn't exist yet (first launch).
    pub fn load(path: &Path) -> Option<Settings> {
        fs::read_to_string(path).ok().map(|text| Settings::from_json(&text))
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, self.to_json())?;
        fs::rename(&tmp, path)
    }
}

/// `$XDG_CONFIG_HOME/shotmate/settings.json`, falling back to `~/.config`.
pub fn settings_path(xdg_config_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    config_dir(xdg_config_home, home).map(|dir| dir.join("shotmate").join("settings.json"))
}

pub fn config_dir(xdg_config_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    // The XDG spec says relative paths must be ignored.
    match xdg_config_home.filter(|p| Path::new(p).is_absolute()) {
        Some(dir) => Some(PathBuf::from(dir)),
        None => home.filter(|h| !h.is_empty()).map(|h| Path::new(h).join(".config")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcut::Modifiers;

    #[test]
    fn json_round_trip() {
        let settings = Settings {
            shortcut: KeyCombo::new("F9", Modifiers::CTRL),
            after_capture: AfterCaptureAction::CopyAndSave,
            launch_at_login: false,
            annotation_color: AnnotationColor::Blue,
            line_weight: LineWeight::Thick,
            last_save_directory: Some(PathBuf::from("/home/me/Pictures")),
        };
        assert_eq!(Settings::from_json(&settings.to_json()), settings);
    }

    #[test]
    fn json_uses_stable_names() {
        let json = Settings::default().to_json();
        assert!(json.contains(r#""after_capture": "copy""#), "{json}");
        assert!(json.contains(r#""annotation_color": "red""#), "{json}");
        assert!(json.contains(r#""line_weight": "medium""#), "{json}");
    }

    #[test]
    fn garbage_and_missing_fields_fall_back_to_defaults() {
        assert_eq!(Settings::from_json("not json"), Settings::default());
        assert_eq!(Settings::from_json("[]"), Settings::default());
        let partial = Settings::from_json(r#"{"after_capture":"save","line_weight":"huge","unknown":1}"#);
        assert_eq!(partial.after_capture, AfterCaptureAction::Save);
        assert_eq!(partial.line_weight, LineWeight::Medium);
        assert_eq!(partial.shortcut, KeyCombo::default());
    }

    #[test]
    fn invalid_saved_shortcut_is_replaced_by_default() {
        let s = Settings::from_json(r#"{"shortcut":{"key":"Escape","modifiers":["ctrl"]}}"#);
        assert_eq!(s.shortcut, KeyCombo::default());
        let s = Settings::from_json(r#"{"shortcut":{"key":"F8","modifiers":[]}}"#);
        assert_eq!(s.shortcut, KeyCombo::new("F8", Modifiers::NONE));
    }

    #[test]
    fn config_path_follows_xdg_rules() {
        assert_eq!(
            settings_path(Some("/cfg"), Some("/home/u")),
            Some(PathBuf::from("/cfg/shotmate/settings.json"))
        );
        assert_eq!(
            settings_path(Some("relative"), Some("/home/u")),
            Some(PathBuf::from("/home/u/.config/shotmate/settings.json"))
        );
        assert_eq!(settings_path(None, None), None);
    }

    #[test]
    fn save_and_load_through_the_filesystem() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("settings-test");
        let path = dir.join("nested").join("settings.json");
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(Settings::load(&path), None);
        let settings = Settings { after_capture: AfterCaptureAction::Save, ..Settings::default() };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), Some(settings));
        let _ = fs::remove_dir_all(&dir);
    }
}

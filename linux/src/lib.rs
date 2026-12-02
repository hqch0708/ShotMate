//! ShotMate's toolkit-independent logic: selection geometry, annotation model and math,
//! shortcut model and validation, settings and file naming. The GTK/X11/portal code that
//! uses it lives in the `shotmate` binary.

pub mod annotation;
pub mod autostart;
pub mod files;
pub mod geometry;
pub mod layout;
pub mod selection;
pub mod settings;
pub mod shortcut;

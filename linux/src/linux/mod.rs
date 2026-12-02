mod alerts;
mod app;
mod autostart;
mod clipboard;
mod coordinator;
mod draw;
mod grab;
mod hotkey;
mod hud;
mod overlay;
mod saver;
mod settings_window;
mod tool_state;
mod toolbar;
mod tray;

pub const APP_ID: &str = "io.github.shimentosh.ShotMate";

pub use app::run;

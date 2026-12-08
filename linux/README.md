# ShotMate for Linux

The Ubuntu/Linux version of ShotMate: **hotkey → select → mark up → paste**. A tiny tray app written in Rust with GTK4 that copies annotated screenshots straight to your clipboard. It works on **X11 and Wayland** (GNOME on Ubuntu 24.04 by default), supports multiple monitors and HiDPI, and has no network code beyond the D-Bus calls the desktop portals need.

| | |
| --- | --- |
| **Requires** | Ubuntu 24.04 or newer (GTK ≥ 4.10), or any distro with GTK 4.10+ |
| **Not supported** | Ubuntu 22.04: it ships GTK 4.6, which lacks the file and alert dialogs ShotMate uses |
| **Sessions** | X11 and Wayland (GNOME/mutter; other compositors with the screenshot portal should work too) |
| **Default shortcut** | **Ctrl+Shift+A** (see [Hotkey notes](#hotkey-notes)) |

## Install

Build the `.deb` yourself (below) or download the `shotmate-deb` artifact from the *Build Linux* GitHub Action, then:

```sh
sudo apt install ./shotmate_0.1.0-1_amd64.deb
```

It installs `/usr/bin/shotmate`, the desktop entry, icons and AppStream metadata. Launch **ShotMate** from the app grid or run `shotmate`. On first launch it opens Settings once, turns on *Launch at Login* and puts an icon in the system tray.

> **Tray icon on GNOME:** Ubuntu ships the *AppIndicator* extension enabled. On other GNOME setups install *AppIndicator and KStatusNotifierItem Support*. Without a tray everything still works through the command line below.

## Usage

| Action | Shortcut |
| --- | --- |
| Start a capture | **Ctrl+Shift+A** (customizable), tray icon › Capture Screenshot, or `shotmate --capture` |
| Select an area | Drag. Click without dragging to capture the whole monitor. |
| Move / resize the selection | Drag inside it (**Ctrl**-drag while a tool is active) / drag an edge or handle. **← → ↑ ↓** nudge (Shift for 10 px). Drag outside it to start a new selection. |
| Edit a mark | Drag a mark to move it (with no tool active). Drag the dot in the middle of a selected mark to move it (any tool), or the corner and end dots of a box or arrow to reshape it. **Delete** removes it. |
| Pen · Arrow · Rectangle · Text | **P** · **A** · **R** · **T** (press again to go back to moving) |
| Undo | **Ctrl+Z** |
| Finish with the After Capture action | **Enter**, or double-click the selection |
| Copy | **Ctrl+C** always copies |
| Save as PNG | **Ctrl+S** |
| Cancel | **Esc**, **Ctrl+W** or right-click |

Text annotations: click inside the selection with the Text tool, type, then press Enter, Esc or click elsewhere to place it (empty text is discarded).

### Command line

ShotMate is a single-instance app (D-Bus application id `io.github.shimentosh.ShotMate`). These commands talk to the running instance, or start one if needed:

```sh
shotmate --capture    # start a capture
shotmate --settings   # open Settings
shotmate --quit       # quit the tray app
```

### Settings

Stored in `$XDG_CONFIG_HOME/shotmate/settings.json` (usually `~/.config/shotmate/settings.json`).

- **Shortcut**: *Change Shortcut* records a combination, *Reset* restores the default. Modifier-only combinations, Esc, plain letters (without Ctrl/Alt/Super) and standard shortcuts such as Ctrl+C, Alt+F4, Alt+Tab or Super+L are rejected. F1–F24 and Print work on their own. Combinations GNOME already uses (Print, Ctrl+Print, Shift+Print, Ctrl+Alt+T, Super+D …) show a warning.
- **After Capture**: *Copy to Clipboard* (default), *Save to File* or *Copy + Save*. Saved files go to the last folder you used in *Save As*, else `~/Pictures`, `~/Desktop` or your home folder, named `ShotMate 2026-03-07 at 09.05.01.png` (a counter is added if it exists).
- **Launch at Login**: on by default. Implemented as `~/.config/autostart/shotmate.desktop`.

The annotation color and thickness you pick in the toolbar are remembered.

## Hotkey notes

**Default is Ctrl+Shift+A, not Ctrl+Shift+S**: the macOS default (⇧⌘S) maps to Ctrl+Shift+S, but that is *Save As* in GIMP, LibreOffice, gedit, VS Code and many other Linux apps, and a global shortcut steals it from all of them. Ctrl+Shift+A is less contested (but it is Select All in GNOME Terminal and Search Tabs in Chrome). If it clashes with something of yours, change it in Settings. The default is a single constant (`DEFAULT_KEY` in `src/shortcut.rs`).

- **X11**: the key is grabbed with `XGrabKey` (via x11rb), including the Caps Lock and Num Lock variants. If another program already owns the combination, Settings tells you.
- **Wayland**: apps can't grab keys, so ShotMate asks the *GlobalShortcuts* desktop portal (`xdg-desktop-portal`). GNOME may show a confirmation dialog the first time, and whatever you pick there wins over ShotMate's suggestion; Settings shows the trigger the desktop assigned. If your desktop has no such portal (**GNOME 47 and older, which includes Ubuntu 24.04's GNOME 46**), Settings explains this and the global shortcut is simply unavailable. Do this instead:

  *GNOME Settings › Keyboard › View and Customize Shortcuts › Custom Shortcuts › +*, name it "ShotMate", command `shotmate --capture`, and choose your keys.

## Wayland notes

- Capturing uses the **Screenshot portal** (non-interactive). The first time, GNOME asks whether to allow ShotMate to take screenshots; if you deny it, ShotMate shows a message and nothing is captured. The temporary file the portal writes is deleted right after it is read.
- One full-screen overlay window is shown per monitor. The selection is confined to the monitor where the drag starts.
- The clipboard is owned by the running ShotMate process (as `image/png`), so **keep the tray app running** after copying until you have pasted. Wayland has no clipboard persistence without it.
- The "Copied to Clipboard" confirmation is a small window; Wayland doesn't let apps choose where it goes, so the compositor places it.

## Build from source

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libx11-dev curl
curl https://sh.rustup.rs -sSf | sh        # a recent stable Rust (Ubuntu's packaged rustc is too old)

cd linux
cargo run --release              # run it
cargo test                       # unit tests
cargo install cargo-deb && cargo deb   # → target/debian/shotmate_<version>_<arch>.deb
```

The portable logic (selection geometry, annotation model and math, shortcut validation, settings, file naming, layout) lives in the `shotmate` library and has **no GTK dependency**, so `cargo test --lib` also runs on macOS and other systems.

### Project structure

| Path | Responsibility |
| --- | --- |
| `src/selection.rs` | Selection geometry: create, move, resize, flip, hit-test (mirrors `SelectionManager.swift`) |
| `src/annotation.rs` | Pen/arrow/rectangle/text model, arrow and pen math, undo canvas |
| `src/shortcut.rs` | Key combo model and validation (mirrors `ShortcutValidator.swift`) |
| `src/layout.rs` | Toolbar/badge placement, selection → image pixels, per-monitor crops, session detection |
| `src/settings.rs`, `src/files.rs`, `src/autostart.rs` | JSON settings, file naming/uniquifying, autostart entry |
| `src/linux/grab.rs` | Screen capture: x11rb `GetImage` (X11) / Screenshot portal (Wayland) |
| `src/linux/hotkey.rs` | `XGrabKey` thread / GlobalShortcuts portal via `ashpd` |
| `src/linux/overlay.rs`, `toolbar.rs`, `draw.rs` | Per-monitor overlay window, floating toolbar, cairo/Pango drawing and export |
| `src/linux/coordinator.rs` | Capture session lifecycle, output (clipboard, files, Save As) |
| `src/linux/tray.rs`, `settings_window.rs`, `app.rs` | StatusNotifierItem tray (`ksni`), settings UI, single-instance application |
| `data/` | Desktop entry, AppStream metadata, hicolor icons (generated from `docs/assets/icon-512.png`) |

## Known limitations

- Ubuntu 22.04 (GTK 4.6) isn't supported.
- Capturing on Wayland depends on the compositor's Screenshot portal; with mixed fractional scales the per-monitor crop assumes the portal image covers the whole desktop at one uniform scale.
- The confirmation toast is a normal window: its position is chosen by the window manager, and on some X11 setups it can briefly take keyboard focus.
- PNGs don't record a DPI, so HiDPI captures paste at their pixel size.

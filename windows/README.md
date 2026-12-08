# ShotMate for Windows

The native Windows version of ShotMate: **hotkey → select → mark up → Ctrl+V.** A tiny tray app (C# / WPF on .NET 8, no third-party dependencies, no network code) that copies annotated screenshots straight to your clipboard.

Requires Windows 10 or 11 (x64) and the [.NET 8 Desktop Runtime](https://dotnet.microsoft.com/download/dotnet/8.0/runtime). If it's missing, Windows shows a prompt that opens the download page; install it and run `ShotMate.exe` again.

## Use it

Run `ShotMate.exe`. It lives in the notification area (tray); click the icon for **Capture Screenshot**, **Settings** and **Quit**. Launch at Login is on by default.

| Action | Shortcut |
| --- | --- |
| Start a capture | **Ctrl+Shift+S** (customizable) or tray icon › Capture Screenshot |
| Select an area | Drag. Click without dragging to capture the whole monitor. |
| Move / resize the selection | Drag inside it (**Ctrl**-drag while a tool is active) / drag an edge or handle. **← → ↑ ↓** nudge (Shift for 10 px). Drag outside it to start a new selection. |
| Edit a mark | Drag a mark to move it (with no tool active). Drag the dot in the middle of a selected mark to move it (any tool), or the corner and end dots of a box or arrow to reshape it. **Delete** removes it. |
| Pen · Arrow · Rectangle · Text | **P** · **A** · **R** · **T** (press again to switch back to move) |
| Undo | **Ctrl+Z** |
| Finish with the After Capture action | **Enter**, or double-click the selection |
| Copy | **Ctrl+C** |
| Save as PNG | **Ctrl+S** |
| Cancel | **Esc**, **Ctrl+W** or right-click |

After finishing, ShotMate returns you to the window you were using, so **Ctrl+V** works immediately.

**Settings** (tray icon › Settings):

- **Shortcut**: *Change Shortcut*, then press a combination. Shortcuts that would break typing (like Shift+A) or standard commands (like Ctrl+C, Alt+F4, Win+L) are rejected. Ones Windows already uses (Win+Shift+S, Print Screen) show a warning. F1–F24 work on their own. If another app already owns the shortcut, ShotMate says so.
- **After Capture**: *Copy to Clipboard* (default), *Save to File* or *Copy + Save*. Saved files go to the last-used folder (Desktop by default) as `ShotMate yyyy-MM-dd at HH.mm.ss.png`.
- **Launch at Login**: stored under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

Settings are stored in `%APPDATA%\ShotMate\settings.json`.

## Build

Requires the [.NET 8 SDK](https://dotnet.microsoft.com/download/dotnet/8.0).

```powershell
cd windows
dotnet test                              # unit tests for ShotMate.Core
dotnet run --project src/ShotMate.App    # run from source
./build.ps1                              # dist/ShotMate-win-x64.zip
```

`build.ps1` runs `dotnet publish -c Release -r <rid> --self-contained false -p:PublishSingleFile=true` for each runtime and zips the single `ShotMate.exe` (a few hundred KB, since it relies on the installed runtime).

The WPF project can also be compiled on macOS or Linux with `-p:EnableWindowsTargeting=true` (it only runs on Windows).

## Project structure

| Folder | Responsibility |
| --- | --- |
| `src/ShotMate.Core` | Platform-independent logic: selection geometry, toolbar placement, shortcut model and validation, annotation models and math, settings, file naming |
| `src/ShotMate.App/Capture` | Per-monitor overlay, capture coordinator, selection chrome, toolbar |
| `src/ShotMate.App/Annotation` | Drawing of pen, arrow, rectangle and text, shared by the live preview and the export |
| `src/ShotMate.App/Output` | Clipboard (PNG + DIB), PNG saving, rendering, toast, error dialogs |
| `src/ShotMate.App/Hotkey`, `Shell`, `Settings` | `RegisterHotKey`, tray icon, Launch at Login, settings window |
| `src/ShotMate.App/Native` | Win32 P/Invoke, GDI screen grab, monitor enumeration |
| `tests/ShotMate.Core.Tests` | xUnit tests for `ShotMate.Core` |

## Notes

- The process is per-monitor DPI v2 aware (see `app.manifest`). Each monitor's overlay is pinned to its exact pixel rectangle, the screen is grabbed with GDI at native resolution, and screenshots are exported at that same pixel density, including on mixed-DPI setups and monitors left of or above the primary one.
- Protected content (some video players, DRM) is captured as black by Windows itself.
- The default shortcut is Ctrl+Shift+S because Windows owns Win+Shift+S.

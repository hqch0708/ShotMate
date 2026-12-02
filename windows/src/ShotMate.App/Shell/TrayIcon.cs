using System.Runtime.InteropServices;
using ShotMate.Native;

namespace ShotMate.Shell;

/// <summary>The notification-area icon and its menu, driven directly through Shell_NotifyIcon.</summary>
internal sealed class TrayIcon : IDisposable
{
    private const uint IconId = 1;
    private const uint CallbackMessage = NativeMethods.WM_APP + 1;
    private const int CommandCapture = 1;
    private const int CommandSettings = 2;
    private const int CommandQuit = 3;

    private readonly MessageWindow window;
    private readonly uint taskbarCreatedMessage;
    private IntPtr icon;
    private bool added;
    private string shortcutText = "";

    public TrayIcon(MessageWindow window)
    {
        this.window = window;
        taskbarCreatedMessage = NativeMethods.RegisterWindowMessage("TaskbarCreated");
        window.AddHook(WndProc);
    }

    public event Action? CaptureRequested;

    public event Action? SettingsRequested;

    public event Action? QuitRequested;

    /// <summary>Shown beside "Capture Screenshot" and in the tooltip; empty when no shortcut is active.</summary>
    public string ShortcutText
    {
        get => shortcutText;
        set
        {
            shortcutText = value;
            if (added) Notify(NativeMethods.NIM_MODIFY, NativeMethods.NIF_TIP);
        }
    }

    public void Show()
    {
        var monitors = MonitorInfo.GetAll();
        var dpi = monitors.FirstOrDefault(m => m.IsPrimary)?.Dpi ?? 96;
        icon = IconLoader.Load(NativeMethods.GetSystemMetricsForDpi(NativeMethods.SM_CXSMICON, dpi));
        Add();
    }

    /// <summary>A one-off notification balloon next to the icon.</summary>
    public void ShowBalloon(string title, string text)
    {
        if (!added) return;
        var data = CreateData(NativeMethods.NIF_INFO);
        data.szInfoTitle = title;
        data.szInfo = text;
        data.dwInfoFlags = 0x1; // NIIF_INFO
        NativeMethods.Shell_NotifyIcon(NativeMethods.NIM_MODIFY, ref data);
    }

    public void Dispose()
    {
        if (added)
        {
            var data = CreateData(0);
            NativeMethods.Shell_NotifyIcon(NativeMethods.NIM_DELETE, ref data);
            added = false;
        }
        if (icon != IntPtr.Zero)
        {
            NativeMethods.DestroyIcon(icon);
            icon = IntPtr.Zero;
        }
    }

    private void Add() => added = Notify(NativeMethods.NIM_ADD, NativeMethods.NIF_MESSAGE | NativeMethods.NIF_ICON | NativeMethods.NIF_TIP);

    private bool Notify(uint message, uint flags)
    {
        var data = CreateData(flags);
        return NativeMethods.Shell_NotifyIcon(message, ref data);
    }

    private NativeMethods.NOTIFYICONDATA CreateData(uint flags) => new()
    {
        cbSize = Marshal.SizeOf<NativeMethods.NOTIFYICONDATA>(),
        hWnd = window.Handle,
        uID = IconId,
        uFlags = flags,
        uCallbackMessage = CallbackMessage,
        hIcon = icon,
        szTip = shortcutText.Length > 0 ? $"ShotMate ({shortcutText})" : "ShotMate",
        szInfo = "",
        szInfoTitle = "",
    };

    private IntPtr WndProc(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (msg == CallbackMessage)
        {
            handled = true;
            var mouseMessage = (int)(lParam.ToInt64() & 0xFFFF);
            if (mouseMessage is NativeMethods.WM_LBUTTONUP or NativeMethods.WM_RBUTTONUP) ShowMenu();
        }
        else if (msg == taskbarCreatedMessage)
        {
            // Explorer restarted and dropped every tray icon.
            Add();
        }
        return IntPtr.Zero;
    }

    private void ShowMenu()
    {
        var menu = NativeMethods.CreatePopupMenu();
        var capture = shortcutText.Length > 0 ? $"Capture Screenshot\t{shortcutText}" : "Capture Screenshot";
        NativeMethods.AppendMenu(menu, NativeMethods.MF_STRING, (UIntPtr)CommandCapture, capture);
        NativeMethods.AppendMenu(menu, NativeMethods.MF_STRING, (UIntPtr)CommandSettings, "Settings…");
        NativeMethods.AppendMenu(menu, NativeMethods.MF_SEPARATOR, UIntPtr.Zero, null);
        NativeMethods.AppendMenu(menu, NativeMethods.MF_STRING, (UIntPtr)CommandQuit, "Quit ShotMate");

        NativeMethods.GetCursorPos(out var cursor);

        // The menu only dismisses on an outside click if the owner window is in the foreground.
        NativeMethods.SetForegroundWindow(window.Handle);
        var command = NativeMethods.TrackPopupMenuEx(
            menu,
            NativeMethods.TPM_RETURNCMD | NativeMethods.TPM_RIGHTBUTTON | NativeMethods.TPM_BOTTOMALIGN | NativeMethods.TPM_NONOTIFY,
            cursor.X, cursor.Y, window.Handle, IntPtr.Zero);
        NativeMethods.PostMessage(window.Handle, NativeMethods.WM_NULL, IntPtr.Zero, IntPtr.Zero);
        NativeMethods.DestroyMenu(menu);

        switch (command)
        {
            case CommandCapture: CaptureRequested?.Invoke(); break;
            case CommandSettings: SettingsRequested?.Invoke(); break;
            case CommandQuit: QuitRequested?.Invoke(); break;
        }
    }
}

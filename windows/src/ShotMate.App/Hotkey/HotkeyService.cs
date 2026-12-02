using ShotMate.Core;
using ShotMate.Native;
using ShotMate.Shell;

namespace ShotMate.Hotkey;

/// <summary>The global capture shortcut, registered with RegisterHotKey on the hidden message window.</summary>
internal sealed class HotkeyService
{
    private const int HotkeyId = 0x5348; // "SH"

    private readonly MessageWindow window;

    public HotkeyService(MessageWindow window)
    {
        this.window = window;
        window.AddHook(WndProc);
    }

    /// <summary>Raised on the UI thread when the registered shortcut is pressed.</summary>
    public event Action? Pressed;

    public bool IsRegistered { get; private set; }

    /// <summary>Returns false when another app already owns the combination.</summary>
    public bool TryRegister(KeyCombo combo)
    {
        Unregister();
        IsRegistered = NativeMethods.RegisterHotKey(window.Handle, HotkeyId, (uint)combo.Modifiers | NativeMethods.MOD_NOREPEAT, combo.VirtualKey);
        return IsRegistered;
    }

    public void Unregister()
    {
        if (!IsRegistered) return;
        NativeMethods.UnregisterHotKey(window.Handle, HotkeyId);
        IsRegistered = false;
    }

    private IntPtr WndProc(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (msg == NativeMethods.WM_HOTKEY && wParam.ToInt32() == HotkeyId)
        {
            handled = true;
            Pressed?.Invoke();
        }
        return IntPtr.Zero;
    }
}

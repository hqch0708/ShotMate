using System.Diagnostics;

namespace ShotMate.Native;

internal static class ForegroundHelper
{
    /// <summary>The foreground window unless it belongs to ShotMate itself.</summary>
    public static IntPtr CurrentForeignWindow()
    {
        var hwnd = NativeMethods.GetForegroundWindow();
        if (hwnd == IntPtr.Zero) return IntPtr.Zero;
        NativeMethods.GetWindowThreadProcessId(hwnd, out var pid);
        return pid == (uint)Environment.ProcessId ? IntPtr.Zero : hwnd;
    }

    public static bool BelongsToThisProcess(IntPtr hwnd)
    {
        if (hwnd == IntPtr.Zero) return false;
        NativeMethods.GetWindowThreadProcessId(hwnd, out var pid);
        return pid == (uint)Environment.ProcessId;
    }

    /// <summary>
    /// Brings <paramref name="hwnd"/> to the foreground. Windows only lets the foreground
    /// process do that, so the input queues are attached for the call, with a synthetic Alt
    /// tap as a fallback.
    /// </summary>
    public static bool Activate(IntPtr hwnd)
    {
        if (hwnd == IntPtr.Zero || !NativeMethods.IsWindow(hwnd)) return false;
        if (NativeMethods.GetForegroundWindow() == hwnd) return true;

        var foreground = NativeMethods.GetForegroundWindow();
        var foregroundThread = foreground == IntPtr.Zero ? 0 : NativeMethods.GetWindowThreadProcessId(foreground, out _);
        var currentThread = NativeMethods.GetCurrentThreadId();
        var attached = foregroundThread != 0 && foregroundThread != currentThread
            && NativeMethods.AttachThreadInput(currentThread, foregroundThread, true);
        try
        {
            NativeMethods.BringWindowToTop(hwnd);
            NativeMethods.SetForegroundWindow(hwnd);
        }
        finally
        {
            if (attached) NativeMethods.AttachThreadInput(currentThread, foregroundThread, false);
        }

        if (NativeMethods.GetForegroundWindow() == hwnd) return true;

        // Pressing and releasing Alt marks this process as having received input recently.
        NativeMethods.keybd_event(NativeMethods.VK_MENU, 0, NativeMethods.KEYEVENTF_EXTENDEDKEY, UIntPtr.Zero);
        NativeMethods.keybd_event(NativeMethods.VK_MENU, 0, NativeMethods.KEYEVENTF_EXTENDEDKEY | NativeMethods.KEYEVENTF_KEYUP, UIntPtr.Zero);
        NativeMethods.SetForegroundWindow(hwnd);
        var succeeded = NativeMethods.GetForegroundWindow() == hwnd;
        if (!succeeded) Debug.WriteLine("ShotMate: could not take the foreground.");
        return succeeded;
    }
}

using System.Windows.Interop;

namespace ShotMate.Shell;

/// <summary>
/// A hidden top-level window that receives the hot key, the tray icon's callbacks and the
/// "TaskbarCreated" broadcast (which message-only windows never get).
/// </summary>
internal sealed class MessageWindow : IDisposable
{
    private readonly HwndSource source;

    public MessageWindow()
    {
        // Created without WS_VISIBLE, so it never appears.
        source = new HwndSource(0, Native.NativeMethods.WS_POPUP, 0, 0, 0, 0, 0, "ShotMate.MessageWindow", IntPtr.Zero);
    }

    public IntPtr Handle => source.Handle;

    public void AddHook(HwndSourceHook hook) => source.AddHook(hook);

    public void Dispose() => source.Dispose();
}

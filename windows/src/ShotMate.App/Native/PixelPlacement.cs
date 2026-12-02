using System.Windows;
using System.Windows.Interop;
using System.Windows.Threading;

namespace ShotMate.Native;

/// <summary>
/// Pins a WPF window to an exact rectangle of physical pixels. WPF's own Left/Top/Width/Height are
/// DIPs of whichever monitor's DPI it assumes at the time, which is unreliable across monitors with
/// different scaling, so the window is positioned with SetWindowPos and re-pinned after WPF reacts
/// to a DPI change.
/// </summary>
internal sealed class PixelPlacement
{
    private readonly Window window;
    private readonly bool topmost;

    public PixelPlacement(Window window, Int32Rect pixels, bool topmost = true)
    {
        this.window = window;
        this.topmost = topmost;
        Pixels = pixels;
        window.SourceInitialized += (_, _) => Apply();
        window.ContentRendered += (_, _) => Apply();
        window.DpiChanged += (_, _) => window.Dispatcher.BeginInvoke(DispatcherPriority.Background, Apply);
    }

    public Int32Rect Pixels { get; set; }

    public void Apply()
    {
        var handle = new WindowInteropHelper(window).Handle;
        if (handle == IntPtr.Zero) return;

        NativeMethods.SetWindowPos(
            handle,
            topmost ? NativeMethods.HWND_TOPMOST : IntPtr.Zero,
            Pixels.X, Pixels.Y, Pixels.Width, Pixels.Height,
            NativeMethods.SWP_NOACTIVATE | (topmost ? 0u : 0x0004u /* SWP_NOZORDER */));
    }
}

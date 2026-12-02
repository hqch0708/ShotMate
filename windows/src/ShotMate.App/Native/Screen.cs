using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using ShotMate.Output;

namespace ShotMate.Native;

/// <summary>A display in virtual-screen pixels (the primary monitor starts at 0,0; others can be negative).</summary>
internal sealed record MonitorInfo(IntPtr Handle, int X, int Y, int Width, int Height, Int32Rect Work, uint Dpi, bool IsPrimary)
{
    public double Scale => Dpi / 96.0;

    public Int32Rect Bounds => new(X, Y, Width, Height);

    public static List<MonitorInfo> GetAll()
    {
        var monitors = new List<MonitorInfo>();
        NativeMethods.EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (IntPtr handle, IntPtr hdc, ref NativeMethods.RECT rect, IntPtr data) =>
        {
            var info = new NativeMethods.MONITORINFOEX { cbSize = Marshal.SizeOf<NativeMethods.MONITORINFOEX>() };
            if (!NativeMethods.GetMonitorInfo(handle, ref info)) return true;

            uint dpi = 96;
            if (NativeMethods.GetDpiForMonitor(handle, NativeMethods.MDT_EFFECTIVE_DPI, out var dpiX, out _) == 0 && dpiX > 0)
            {
                dpi = dpiX;
            }

            var r = info.rcMonitor;
            var w = info.rcWork;
            monitors.Add(new MonitorInfo(handle, r.Left, r.Top, r.Width, r.Height, new Int32Rect(w.Left, w.Top, w.Width, w.Height), dpi, (info.dwFlags & NativeMethods.MONITORINFOF_PRIMARY) != 0));
            return true;
        }, IntPtr.Zero);
        return monitors;
    }

    /// <summary>The monitor containing the cursor, else the primary one.</summary>
    public static MonitorInfo? FromCursor(IReadOnlyList<MonitorInfo> monitors)
    {
        if (NativeMethods.GetCursorPos(out var point))
        {
            var hit = monitors.FirstOrDefault(m => point.X >= m.X && point.X < m.X + m.Width && point.Y >= m.Y && point.Y < m.Y + m.Height);
            if (hit is not null) return hit;
        }
        return monitors.FirstOrDefault(m => m.IsPrimary) ?? monitors.FirstOrDefault();
    }
}

/// <summary>Grabs a monitor's pixels with GDI at native resolution.</summary>
internal static class ScreenCapturer
{
    /// <summary>
    /// Safe to call off the UI thread. CAPTUREBLT is needed to include layered windows (tooltips,
    /// transparent app windows); the capture overlays are excluded through their display affinity
    /// and are all but invisible (alpha 1/255) until the grab has finished.
    /// </summary>
    public static BitmapSource Capture(MonitorInfo monitor)
    {
        var screenDc = NativeMethods.GetDC(IntPtr.Zero);
        if (screenDc == IntPtr.Zero) throw new CaptureException("Couldn't access the screen.");

        var memoryDc = IntPtr.Zero;
        var bitmap = IntPtr.Zero;
        var previous = IntPtr.Zero;
        try
        {
            memoryDc = NativeMethods.CreateCompatibleDC(screenDc);
            var info = new NativeMethods.BITMAPINFO
            {
                bmiHeader = new NativeMethods.BITMAPINFOHEADER
                {
                    biSize = (uint)Marshal.SizeOf<NativeMethods.BITMAPINFOHEADER>(),
                    biWidth = monitor.Width,
                    biHeight = -monitor.Height, // top-down
                    biPlanes = 1,
                    biBitCount = 32,
                    biCompression = NativeMethods.BI_RGB,
                },
            };
            bitmap = NativeMethods.CreateDIBSection(screenDc, ref info, NativeMethods.DIB_RGB_COLORS, out var bits, IntPtr.Zero, 0);
            if (bitmap == IntPtr.Zero || bits == IntPtr.Zero) throw new CaptureException("Not enough memory to capture the screen.");

            previous = NativeMethods.SelectObject(memoryDc, bitmap);
            if (!NativeMethods.BitBlt(memoryDc, 0, 0, monitor.Width, monitor.Height, screenDc, monitor.X, monitor.Y, NativeMethods.SRCCOPY | NativeMethods.CAPTUREBLT))
            {
                throw new CaptureException("Windows refused to give ShotMate the screen contents.");
            }

            // The alpha byte of a screen blit is undefined, so treat the pixels as opaque (Bgr32).
            var stride = monitor.Width * 4;
            var image = BitmapSource.Create(monitor.Width, monitor.Height, 96, 96, PixelFormats.Bgr32, null, bits, stride * monitor.Height, stride);
            image.Freeze();
            return image;
        }
        finally
        {
            if (previous != IntPtr.Zero) NativeMethods.SelectObject(memoryDc, previous);
            if (bitmap != IntPtr.Zero) NativeMethods.DeleteObject(bitmap);
            if (memoryDc != IntPtr.Zero) NativeMethods.DeleteDC(memoryDc);
            NativeMethods.ReleaseDC(IntPtr.Zero, screenDc);
        }
    }
}

internal sealed class CaptureException : UserFacingException
{
    public CaptureException(string message) : base(message)
    {
    }
}

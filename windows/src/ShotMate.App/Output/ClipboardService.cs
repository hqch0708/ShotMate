using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace ShotMate.Output;

internal sealed class ClipboardException : UserFacingException
{
    public ClipboardException(string message) : base(message)
    {
    }
}

/// <summary>Puts the finished screenshot on the clipboard as an image every app can paste.</summary>
internal static class ClipboardService
{
    private const int Attempts = 8;
    private const int RetryDelayMilliseconds = 40;

    public static void Copy(RenderedScreenshot screenshot)
    {
        // "PNG" is what browsers, Electron apps, Slack and Office read; the DIB is the classic
        // format Paint and older apps expect. Windows derives CF_BITMAP and CF_DIBV5 from it.
        var data = new DataObject();
        data.SetData("PNG", new MemoryStream(screenshot.PngData));
        data.SetData(DataFormats.Dib, new MemoryStream(BuildDib(screenshot.Image)));

        for (var attempt = 1; ; attempt++)
        {
            try
            {
                Clipboard.SetDataObject(data, copy: true);
                return;
            }
            catch (COMException) when (attempt < Attempts)
            {
                // Another process (a clipboard manager, remote desktop) has the clipboard open for a moment.
                Thread.Sleep(RetryDelayMilliseconds);
            }
            catch (COMException)
            {
                throw new ClipboardException("ShotMate couldn't copy the screenshot to the clipboard. Another app may be using it. Please try again.");
            }
        }
    }

    /// <summary>A bottom-up 24-bit packed DIB (BITMAPINFOHEADER + pixels); opaque, so no stray alpha confuses the receiver.</summary>
    internal static byte[] BuildDib(BitmapSource image)
    {
        var converted = new FormatConvertedBitmap(image, PixelFormats.Bgr24, null, 0);
        var width = converted.PixelWidth;
        var height = converted.PixelHeight;
        var sourceStride = width * 3;
        var source = new byte[sourceStride * height];
        converted.CopyPixels(source, sourceStride, 0);

        var stride = (sourceStride + 3) & ~3;
        const int headerSize = 40;
        var dib = new byte[headerSize + stride * height];

        BitConverter.TryWriteBytes(dib.AsSpan(0, 4), headerSize);
        BitConverter.TryWriteBytes(dib.AsSpan(4, 4), width);
        BitConverter.TryWriteBytes(dib.AsSpan(8, 4), height); // positive = bottom-up
        BitConverter.TryWriteBytes(dib.AsSpan(12, 2), (short)1);
        BitConverter.TryWriteBytes(dib.AsSpan(14, 2), (short)24);
        BitConverter.TryWriteBytes(dib.AsSpan(20, 4), stride * height);

        for (var row = 0; row < height; row++)
        {
            Buffer.BlockCopy(source, row * sourceStride, dib, headerSize + (height - 1 - row) * stride, sourceStride);
        }
        return dib;
    }
}

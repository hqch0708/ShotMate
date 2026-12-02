using System.IO;
using System.Windows;

namespace ShotMate.Shell;

/// <summary>Creates native icon handles from the app's embedded multi-size .ico.</summary>
internal static class IconLoader
{
    /// <summary>Returns an HICON for <paramref name="size"/> pixels, or zero if the resource can't be read. The caller owns it.</summary>
    public static IntPtr Load(int size)
    {
        try
        {
            var resource = Application.GetResourceStream(new Uri("pack://application:,,,/Assets/ShotMate.ico", UriKind.Absolute));
            if (resource is null) return IntPtr.Zero;

            using var memory = new MemoryStream();
            resource.Stream.CopyTo(memory);
            var data = memory.ToArray();

            // ICONDIR: reserved, type, count; then one 16-byte ICONDIRENTRY per image.
            var count = BitConverter.ToUInt16(data, 4);
            int bestOffset = 0, bestLength = 0, bestSize = 0;
            for (var index = 0; index < count; index++)
            {
                var entry = 6 + index * 16;
                var entrySize = data[entry] == 0 ? 256 : data[entry];
                var length = BitConverter.ToInt32(data, entry + 8);
                var offset = BitConverter.ToInt32(data, entry + 12);

                var isBetter = bestSize == 0
                    || (bestSize < size && entrySize > bestSize)
                    || (entrySize >= size && entrySize < bestSize);
                if (isBetter)
                {
                    bestSize = entrySize;
                    bestOffset = offset;
                    bestLength = length;
                }
            }
            if (bestLength == 0) return IntPtr.Zero;

            var image = new byte[bestLength];
            Buffer.BlockCopy(data, bestOffset, image, 0, bestLength);
            return Native.NativeMethods.CreateIconFromResourceEx(image, (uint)bestLength, true, 0x00030000, size, size, 0);
        }
        catch (Exception ex) when (ex is IOException or ArgumentException or IndexOutOfRangeException)
        {
            return IntPtr.Zero;
        }
    }
}

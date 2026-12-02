namespace ShotMate.Core;

public readonly record struct PixelRect(int X, int Y, int Width, int Height);

public static class PixelMapping
{
    /// <summary>
    /// Maps a selection in overlay DIPs onto the frozen screen image. Each edge is rounded to the
    /// nearest pixel, so a selection stays the size it was drawn at on fractional display scales.
    /// Returns null when nothing is left after clamping to the image.
    /// </summary>
    public static PixelRect? SelectionToPixels(RectD selection, double scaleX, double scaleY, int imageWidth, int imageHeight)
    {
        var minX = Math.Clamp(Round(selection.MinX * scaleX), 0, imageWidth);
        var minY = Math.Clamp(Round(selection.MinY * scaleY), 0, imageHeight);
        var maxX = Math.Clamp(Round(selection.MaxX * scaleX), 0, imageWidth);
        var maxY = Math.Clamp(Round(selection.MaxY * scaleY), 0, imageHeight);
        if (maxX <= minX || maxY <= minY) return null;
        return new PixelRect(minX, minY, maxX - minX, maxY - minY);
    }

    private static int Round(double value) => (int)Math.Round(value, MidpointRounding.AwayFromZero);
}

using System.IO;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using ShotMate.Core;
using ShotMate.Core.Annotations;
using ShotMate.Marks;

namespace ShotMate.Output;

/// <summary>The finished screenshot: a pixel-exact crop of the display with annotations burned in.</summary>
internal sealed class RenderedScreenshot
{
    private byte[]? png;

    public RenderedScreenshot(BitmapSource image)
    {
        Image = image;
    }

    public BitmapSource Image { get; }

    public byte[] PngData
    {
        get
        {
            if (png is not null) return png;

            var encoder = new PngBitmapEncoder();
            encoder.Frames.Add(BitmapFrame.Create(Image));
            using var stream = new MemoryStream();
            encoder.Save(stream);
            return png = stream.ToArray();
        }
    }
}

/// <summary>Crops the frozen display image and burns annotations in at full resolution.</summary>
internal static class ScreenshotRenderer
{
    /// <param name="viewSize">Size of the overlay in DIPs, i.e. the coordinate space of <paramref name="selection"/> and the annotations.</param>
    public static RenderedScreenshot? Render(BitmapSource image, Size viewSize, RectD selection, IReadOnlyList<Annotation> annotations)
    {
        if (viewSize.Width <= 0 || viewSize.Height <= 0) return null;

        var scaleX = image.PixelWidth / viewSize.Width;
        var scaleY = image.PixelHeight / viewSize.Height;
        if (PixelMapping.SelectionToPixels(selection, scaleX, scaleY, image.PixelWidth, image.PixelHeight) is not { } pixels) return null;

        var cropped = new CroppedBitmap(image, new Int32Rect(pixels.X, pixels.Y, pixels.Width, pixels.Height));
        if (annotations.Count == 0)
        {
            cropped.Freeze();
            return new RenderedScreenshot(cropped);
        }

        var visual = new DrawingVisual();
        RenderOptions.SetBitmapScalingMode(visual, BitmapScalingMode.NearestNeighbor);
        using (var context = visual.RenderOpen())
        {
            context.DrawImage(cropped, new Rect(0, 0, pixels.Width, pixels.Height));

            // Map overlay coordinates (DIPs) onto the cropped pixels: shift to the crop origin, then scale up.
            context.PushTransform(new ScaleTransform(scaleX, scaleY));
            context.PushTransform(new TranslateTransform(-pixels.X / scaleX, -pixels.Y / scaleY));
            foreach (var annotation in annotations)
            {
                AnnotationDrawing.Draw(context, annotation, pixelsPerDip: scaleX);
            }
            context.Pop();
            context.Pop();
        }

        var target = new RenderTargetBitmap(pixels.Width, pixels.Height, 96, 96, PixelFormats.Pbgra32);
        target.Render(visual);
        target.Freeze();
        return new RenderedScreenshot(target);
    }
}

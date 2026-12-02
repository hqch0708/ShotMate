using System.Windows;
using System.Windows.Media;
using ShotMate.Core;
using ShotMate.Core.Annotations;

namespace ShotMate.Marks;

/// <summary>Transparent layer above the frozen screen image that draws the annotations.</summary>
internal sealed class AnnotationLayer : FrameworkElement
{
    private readonly AnnotationDocument document;
    private RectD? clipRect;

    public AnnotationLayer(AnnotationDocument document)
    {
        this.document = document;
        IsHitTestVisible = false;
    }

    /// <summary>Annotations are only visible inside the selection, matching the exported image.</summary>
    public RectD? ClipRect
    {
        get => clipRect;
        set
        {
            clipRect = value;
            InvalidateVisual();
        }
    }

    public void Invalidate() => InvalidateVisual();

    protected override void OnRender(DrawingContext context)
    {
        if (clipRect is not { } clip) return;

        var pixelsPerDip = VisualTreeHelper.GetDpi(this).PixelsPerDip;
        context.PushClip(new RectangleGeometry(new Rect(clip.X, clip.Y, clip.Width, clip.Height)));
        foreach (var annotation in document.Annotations)
        {
            AnnotationDrawing.Draw(context, annotation, pixelsPerDip);
        }
        if (document.InProgress is { } inProgress)
        {
            AnnotationDrawing.Draw(context, inProgress, pixelsPerDip);
        }
        context.Pop();
    }
}

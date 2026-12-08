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
        if (document.Selected is { } selected && document.InProgress is null)
        {
            DrawHandles(context, selected);
        }
        context.Pop();
    }

    /// <summary>Editing aid only: drawn here on the live overlay, never by the exporter.</summary>
    private static void DrawHandles(DrawingContext context, Annotation annotation)
    {
        var pen = new Pen(new SolidColorBrush(Color.FromArgb(0x66, 0, 0, 0)), 1);
        pen.Freeze();
        var points = annotation.MoveHandle is { } move ? annotation.Handles.Append(move) : annotation.Handles;
        foreach (var point in points)
        {
            context.DrawEllipse(Brushes.White, pen, AnnotationDrawing.ToPoint(point), 4, 4);
        }
    }
}

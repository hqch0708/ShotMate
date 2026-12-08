using System.Globalization;
using System.Windows;
using System.Windows.Media;
using ShotMate.Core;
using ShotMate.Core.Annotations;

namespace ShotMate.Marks;

/// <summary>
/// Draws annotations into a WPF <see cref="DrawingContext"/>. One implementation serves both the live
/// preview on the overlay and the full-resolution export, so the two always match.
/// </summary>
internal static class AnnotationDrawing
{
    public static readonly FontFamily TextFontFamily = new("Segoe UI");
    public static readonly FontWeight TextFontWeight = FontWeights.SemiBold;

    private static readonly Typeface TextTypeface = new(TextFontFamily, FontStyles.Normal, TextFontWeight, FontStretches.Normal);

    public static Color ToColor(RgbColor color) => Color.FromRgb(color.R, color.G, color.B);

    public static SolidColorBrush ToBrush(RgbColor color)
    {
        var brush = new SolidColorBrush(ToColor(color));
        brush.Freeze();
        return brush;
    }

    public static Point ToPoint(PointD point) => new(point.X, point.Y);

    public static void Draw(DrawingContext context, Annotation annotation, double pixelsPerDip)
    {
        switch (annotation)
        {
            case PenAnnotation pen: DrawPen(context, pen); break;
            case ArrowAnnotation arrow: DrawArrow(context, arrow); break;
            case RectangleAnnotation rectangle: DrawRectangle(context, rectangle); break;
            case TextAnnotation text: DrawText(context, text, pixelsPerDip); break;
        }
    }

    public static SizeD MeasureText(string text, AnnotationStyle style, double pixelsPerDip)
    {
        var formatted = new FormattedText(
            text,
            CultureInfo.CurrentUICulture,
            FlowDirection.LeftToRight,
            TextTypeface,
            style.FontSize,
            Brushes.Black,
            pixelsPerDip);
        return new SizeD(Math.Ceiling(formatted.Width), Math.Ceiling(formatted.Height));
    }

    private static Pen RoundPen(Brush brush, double width)
    {
        var pen = new Pen(brush, width)
        {
            StartLineCap = PenLineCap.Round,
            EndLineCap = PenLineCap.Round,
            LineJoin = PenLineJoin.Round,
        };
        pen.Freeze();
        return pen;
    }

    private static void DrawPen(DrawingContext context, PenAnnotation annotation)
    {
        var points = annotation.Points;
        if (points.Count == 0) return;

        var brush = ToBrush(annotation.Style.Color);
        var width = annotation.Style.LineWidth;
        var first = ToPoint(points[0]);

        if (points.Count == 1)
        {
            context.DrawEllipse(brush, null, first, width / 2, width / 2);
            return;
        }

        var geometry = new StreamGeometry();
        using (var stream = geometry.Open())
        {
            stream.BeginFigure(first, false, false);
            foreach (var (control, end) in annotation.Curves())
            {
                stream.QuadraticBezierTo(ToPoint(control), ToPoint(end), true, true);
            }
            stream.LineTo(ToPoint(points[^1]), true, true);
        }
        geometry.Freeze();
        context.DrawGeometry(null, RoundPen(brush, width), geometry);
    }

    private static void DrawArrow(DrawingContext context, ArrowAnnotation annotation)
    {
        if (annotation.Shape is not { } shape) return;

        var brush = ToBrush(annotation.Style.Color);
        if (shape.DrawShaft)
        {
            context.DrawLine(RoundPen(brush, annotation.Style.LineWidth), ToPoint(shape.ShaftStart), ToPoint(shape.ShaftEnd));
        }

        var head = new StreamGeometry();
        using (var stream = head.Open())
        {
            stream.BeginFigure(ToPoint(shape.Tip), true, true);
            stream.LineTo(ToPoint(shape.HeadLeft), true, true);
            stream.LineTo(ToPoint(shape.HeadRight), true, true);
        }
        head.Freeze();
        context.DrawGeometry(brush, RoundPen(brush, shape.HeadStrokeWidth), head);
    }

    private static void DrawRectangle(DrawingContext context, RectangleAnnotation annotation)
    {
        var rect = annotation.Rect;
        var pen = new Pen(ToBrush(annotation.Style.Color), annotation.Style.LineWidth) { LineJoin = PenLineJoin.Round };
        pen.Freeze();
        var radius = annotation.CornerRadius;
        context.DrawRoundedRectangle(null, pen, new Rect(rect.X, rect.Y, rect.Width, rect.Height), radius, radius);
    }

    private static void DrawText(DrawingContext context, TextAnnotation annotation, double pixelsPerDip)
    {
        var text = new FormattedText(
            annotation.Text,
            CultureInfo.CurrentUICulture,
            FlowDirection.LeftToRight,
            TextTypeface,
            annotation.Style.FontSize,
            ToBrush(annotation.Style.Color),
            pixelsPerDip);
        context.DrawText(text, ToPoint(annotation.Origin));
    }
}

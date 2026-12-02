namespace ShotMate.Core.Annotations;

/// <summary>
/// A mark drawn on top of the screenshot. Annotations live in the overlay's coordinate space
/// (DIPs, top-left origin), so the same drawing code renders both the live preview and the
/// full-resolution export.
/// </summary>
public abstract class Annotation
{
    protected Annotation(AnnotationStyle style)
    {
        Style = style;
    }

    public AnnotationStyle Style { get; }

    /// <summary>Annotations that are too small to be intentional (a stray click) are discarded.</summary>
    public abstract bool IsEmpty { get; }
}

/// <summary>Freehand stroke, smoothed with quadratic curves through segment midpoints.</summary>
public sealed class PenAnnotation : Annotation
{
    public const double MinimumPointDistance = 0.75;

    private readonly List<PointD> points;

    public PenAnnotation(PointD start, AnnotationStyle style) : base(style)
    {
        points = [start];
    }

    public IReadOnlyList<PointD> Points => points;

    public override bool IsEmpty => points.Count == 0;

    public void Add(PointD point)
    {
        if (points.Count == 0 || points[^1].DistanceTo(point) < MinimumPointDistance) return;
        points.Add(point);
    }

    /// <summary>Quadratic segments: each curves to the midpoint of a point pair using the earlier point as control.</summary>
    public IEnumerable<(PointD Control, PointD End)> Curves()
    {
        for (var index = 1; index < points.Count; index++)
        {
            var previous = points[index - 1];
            var current = points[index];
            yield return (previous, new PointD((previous.X + current.X) / 2, (previous.Y + current.Y) / 2));
        }
    }
}

/// <summary>Straight arrow with a solid head that scales with the line weight.</summary>
public sealed class ArrowAnnotation : Annotation
{
    public ArrowAnnotation(PointD start, PointD end, AnnotationStyle style) : base(style)
    {
        Start = start;
        End = end;
    }

    public PointD Start { get; }

    public PointD End { get; set; }

    public override bool IsEmpty => Start.DistanceTo(End) < 4;

    public ArrowShape? Shape => ArrowShape.Compute(Start, End, Style.LineWidth);
}

/// <summary>Resolved points of an arrow: the shaft line and the filled head triangle.</summary>
public sealed record ArrowShape(
    PointD ShaftStart,
    PointD ShaftEnd,
    bool DrawShaft,
    PointD Tip,
    PointD HeadLeft,
    PointD HeadRight,
    double HeadLength,
    double HeadStrokeWidth)
{
    /// <summary>Null when the arrow is too short to draw.</summary>
    public static ArrowShape? Compute(PointD start, PointD end, double lineWidth)
    {
        var dx = end.X - start.X;
        var dy = end.Y - start.Y;
        var length = Math.Sqrt(dx * dx + dy * dy);
        if (length <= 1) return null;

        var ux = dx / length;
        var uy = dy / length;
        var headLength = Math.Min(Math.Max(lineWidth * 3.5 + 6, 12), length);
        var headHalfWidth = headLength * 0.55;

        var baseX = end.X - ux * headLength;
        var baseY = end.Y - uy * headLength;
        var left = new PointD(baseX + uy * headHalfWidth, baseY - ux * headHalfWidth);
        var right = new PointD(baseX - uy * headHalfWidth, baseY + ux * headHalfWidth);

        // End the shaft inside the head so the round cap never pokes out of the tip.
        var shaftEnd = new PointD(end.X - ux * headLength * 0.6, end.Y - uy * headLength * 0.6);

        return new ArrowShape(start, shaftEnd, length > headLength, end, left, right, headLength, Math.Max(1, lineWidth * 0.5));
    }
}

/// <summary>Rectangular outline dragged from one corner to the other.</summary>
public sealed class RectangleAnnotation : Annotation
{
    public RectangleAnnotation(PointD start, PointD end, AnnotationStyle style) : base(style)
    {
        Start = start;
        End = end;
    }

    public PointD Start { get; }

    public PointD End { get; set; }

    public RectD Rect => RectD.FromPoints(Start, End);

    public override bool IsEmpty => Rect.Width < 3 && Rect.Height < 3;

    public double CornerRadius => Math.Min(Style.LineWidth, Math.Min(Rect.Width / 2, Rect.Height / 2));
}

/// <summary>A single line of text placed on the screenshot.</summary>
public sealed class TextAnnotation : Annotation
{
    public TextAnnotation(string text, PointD origin, AnnotationStyle style) : base(style)
    {
        Text = text;
        Origin = origin;
    }

    public string Text { get; }

    /// <summary>Top-left corner of the text's line box.</summary>
    public PointD Origin { get; }

    public override bool IsEmpty => string.IsNullOrWhiteSpace(Text);
}

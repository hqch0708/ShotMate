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

    /// <summary>Rect enclosing the visible mark.</summary>
    public abstract RectD Bounds { get; }

    /// <summary>Points the user can drag to reshape the mark (empty when it can only be moved).</summary>
    public virtual IReadOnlyList<PointD> Handles => [];

    /// <summary>Point on the mark that drags the whole mark around.</summary>
    public virtual PointD? MoveHandle => null;

    public abstract bool Hit(PointD point, double tolerance);

    public abstract Annotation Translated(SizeD delta);

    public virtual Annotation MovingHandle(int index, PointD point) => this;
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

    private PenAnnotation(List<PointD> points, AnnotationStyle style) : base(style)
    {
        this.points = points;
    }

    public IReadOnlyList<PointD> Points => points;

    public override bool IsEmpty => points.Count == 0;

    public override RectD Bounds
    {
        get
        {
            if (points.Count == 0) return RectD.Zero;
            var rect = RectD.FromPoints(
                new PointD(points.Min(p => p.X), points.Min(p => p.Y)),
                new PointD(points.Max(p => p.X), points.Max(p => p.Y)));
            return rect.Inflated(Style.LineWidth / 2);
        }
    }

    public override PointD? MoveHandle => points.Count == 0 ? null : points[points.Count / 2];

    public override bool Hit(PointD point, double tolerance)
    {
        var reach = tolerance + Style.LineWidth / 2;
        if (points.Count == 0) return false;
        if (points.Count == 1) return point.DistanceTo(points[0]) <= reach;
        for (var index = 1; index < points.Count; index++)
        {
            if (point.DistanceToSegment(points[index - 1], points[index]) <= reach) return true;
        }
        return false;
    }

    public override Annotation Translated(SizeD delta) =>
        new PenAnnotation(points.Select(p => p.Offset(delta)).ToList(), Style);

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

    public override RectD Bounds => RectD.FromPoints(Start, End).Inflated((Style.LineWidth * 3.5 + 6) / 2);

    public override IReadOnlyList<PointD> Handles => [Start, End];

    public override PointD? MoveHandle => new PointD((Start.X + End.X) / 2, (Start.Y + End.Y) / 2);

    public override bool Hit(PointD point, double tolerance) =>
        point.DistanceToSegment(Start, End) <= tolerance + Math.Max(Style.LineWidth, 8) / 2;

    public override Annotation Translated(SizeD delta) => new ArrowAnnotation(Start.Offset(delta), End.Offset(delta), Style);

    public override Annotation MovingHandle(int index, PointD point) =>
        index == 0 ? new ArrowAnnotation(point, End, Style) : new ArrowAnnotation(Start, point, Style);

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

    public override RectD Bounds => Rect.Inflated(Style.LineWidth / 2);

    /// <summary>The four corners, clockwise from the top-left.</summary>
    public override IReadOnlyList<PointD> Handles
    {
        get
        {
            var r = Rect;
            return [new PointD(r.MinX, r.MinY), new PointD(r.MaxX, r.MinY), new PointD(r.MaxX, r.MaxY), new PointD(r.MinX, r.MaxY)];
        }
    }

    /// <summary>Midpoint of the top edge.</summary>
    public override PointD? MoveHandle => new PointD(Rect.MidX, Rect.MinY);

    /// <summary>Only the stroke is hit, not the empty interior.</summary>
    public override bool Hit(PointD point, double tolerance)
    {
        var reach = tolerance + Style.LineWidth / 2;
        var rect = Rect;
        return rect.Inflated(reach).Contains(point) && !(rect.Inset(reach)?.Contains(point) ?? false);
    }

    public override Annotation Translated(SizeD delta) => new RectangleAnnotation(Start.Offset(delta), End.Offset(delta), Style);

    /// <summary>Dragging a corner keeps the opposite corner fixed.</summary>
    public override Annotation MovingHandle(int index, PointD point) =>
        new RectangleAnnotation(Handles[(index + 2) % 4], point, Style);

    public double CornerRadius => Math.Min(Style.LineWidth, Math.Min(Rect.Width / 2, Rect.Height / 2));
}

/// <summary>A single line of text placed on the screenshot.</summary>
public sealed class TextAnnotation : Annotation
{
    /// <param name="size">Measured size of the rendered text; estimated from the font size when unknown.</param>
    public TextAnnotation(string text, PointD origin, AnnotationStyle style, SizeD? size = null) : base(style)
    {
        Text = text;
        Origin = origin;
        Size = size ?? new SizeD(text.Length * style.FontSize * 0.55, style.FontSize * 1.3);
    }

    public string Text { get; }

    /// <summary>Top-left corner of the text's line box.</summary>
    public PointD Origin { get; }

    public SizeD Size { get; }

    public override bool IsEmpty => string.IsNullOrWhiteSpace(Text);

    public override RectD Bounds => new(Origin.X, Origin.Y, Size.Width, Size.Height);

    public override bool Hit(PointD point, double tolerance) => Bounds.Inflated(tolerance).Contains(point);

    public override Annotation Translated(SizeD delta) => new TextAnnotation(Text, Origin.Offset(delta), Style, Size);
}

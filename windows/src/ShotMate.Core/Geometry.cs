namespace ShotMate.Core;

public readonly record struct PointD(double X, double Y)
{
    public static readonly PointD Zero = new(0, 0);

    public double DistanceTo(PointD other) => Math.Sqrt((X - other.X) * (X - other.X) + (Y - other.Y) * (Y - other.Y));
}

public readonly record struct SizeD(double Width, double Height);

/// <summary>Axis-aligned rectangle in a top-left-origin coordinate space.</summary>
public readonly record struct RectD(double X, double Y, double Width, double Height)
{
    public static readonly RectD Zero = new(0, 0, 0, 0);

    public double MinX => X;
    public double MinY => Y;
    public double MaxX => X + Width;
    public double MaxY => Y + Height;
    public double MidX => X + Width / 2;
    public double MidY => Y + Height / 2;

    public static RectD FromPoints(PointD a, PointD b) =>
        new(Math.Min(a.X, b.X), Math.Min(a.Y, b.Y), Math.Abs(b.X - a.X), Math.Abs(b.Y - a.Y));

    /// <summary>Same rectangle with a non-negative width and height.</summary>
    public RectD Standardized
    {
        get
        {
            var x = Width < 0 ? X + Width : X;
            var y = Height < 0 ? Y + Height : Y;
            return new RectD(x, y, Math.Abs(Width), Math.Abs(Height));
        }
    }

    public RectD OffsetBy(double dx, double dy) => new(X + dx, Y + dy, Width, Height);

    /// <summary>Overlap of two standardized rectangles, or null when they are disjoint.</summary>
    public RectD? Intersection(RectD other)
    {
        var a = Standardized;
        var b = other.Standardized;
        var minX = Math.Max(a.MinX, b.MinX);
        var minY = Math.Max(a.MinY, b.MinY);
        var maxX = Math.Min(a.MaxX, b.MaxX);
        var maxY = Math.Min(a.MaxY, b.MaxY);
        if (maxX < minX || maxY < minY) return null;
        return new RectD(minX, minY, maxX - minX, maxY - minY);
    }

    /// <summary>Half-open containment: the min edges are inside, the max edges are not.</summary>
    public bool Contains(PointD point) =>
        point.X >= MinX && point.X < MaxX && point.Y >= MinY && point.Y < MaxY;
}

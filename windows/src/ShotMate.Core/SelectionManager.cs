namespace ShotMate.Core;

public enum SelectionHandle
{
    TopLeft, Top, TopRight, Right, BottomRight, Bottom, BottomLeft, Left
}

public static class SelectionHandles
{
    /// <summary>All handles in the order they are hit-tested within each group.</summary>
    public static readonly IReadOnlyList<SelectionHandle> All = Enum.GetValues<SelectionHandle>();

    public static bool IsCorner(this SelectionHandle handle) =>
        handle is SelectionHandle.TopLeft or SelectionHandle.TopRight or SelectionHandle.BottomRight or SelectionHandle.BottomLeft;

    public static PointD PointIn(this SelectionHandle handle, RectD rect) => handle switch
    {
        SelectionHandle.TopLeft => new PointD(rect.MinX, rect.MinY),
        SelectionHandle.Top => new PointD(rect.MidX, rect.MinY),
        SelectionHandle.TopRight => new PointD(rect.MaxX, rect.MinY),
        SelectionHandle.Right => new PointD(rect.MaxX, rect.MidY),
        SelectionHandle.BottomRight => new PointD(rect.MaxX, rect.MaxY),
        SelectionHandle.Bottom => new PointD(rect.MidX, rect.MaxY),
        SelectionHandle.BottomLeft => new PointD(rect.MinX, rect.MaxY),
        _ => new PointD(rect.MinX, rect.MidY),
    };
}

/// <summary>
/// Geometry for the capture selection: creating, moving, resizing and hit-testing.
/// All rects are in the overlay's top-left-origin DIP coordinates and snapped to whole units.
/// </summary>
public sealed class SelectionManager
{
    public const double MinimumSize = 4;
    private const double HandleHitRadius = 12;
    private const double EdgeHitTolerance = 6;

    public SelectionManager(RectD bounds)
    {
        Bounds = bounds;
    }

    public RectD Bounds { get; }

    public RectD? Rect { get; private set; }

    public void Set(RectD? rect) => Rect = rect is { } value ? Normalized(value) : null;

    public void Clear() => Rect = null;

    /// <summary>
    /// Finishes a drag-to-select. A stray click (below the minimum size) selects the whole display,
    /// unless <paramref name="previous"/> is given, in which case that selection is restored.
    /// </summary>
    public void FinishCreating(RectD? previous)
    {
        if (Rect is { Width: >= MinimumSize, Height: >= MinimumSize }) return;
        Set(previous ?? Bounds);
    }

    public RectD RectFrom(PointD anchor, PointD point) => Normalized(RectD.FromPoints(anchor, point));

    public SelectionHandle? HandleAt(PointD point)
    {
        if (Rect is not { } rect) return null;

        foreach (var handle in SelectionHandles.All.Where(h => h.IsCorner()).Concat(SelectionHandles.All.Where(h => !h.IsCorner())))
        {
            if (handle.PointIn(rect).DistanceTo(point) <= HandleHitRadius) return handle;
        }

        // The whole edge is draggable, not just the handle in its middle.
        const double t = EdgeHitTolerance;
        var withinX = point.X >= rect.MinX - t && point.X <= rect.MaxX + t;
        var withinY = point.Y >= rect.MinY - t && point.Y <= rect.MaxY + t;
        if (withinY && Math.Abs(point.X - rect.MinX) <= t) return SelectionHandle.Left;
        if (withinY && Math.Abs(point.X - rect.MaxX) <= t) return SelectionHandle.Right;
        if (withinX && Math.Abs(point.Y - rect.MinY) <= t) return SelectionHandle.Top;
        if (withinX && Math.Abs(point.Y - rect.MaxY) <= t) return SelectionHandle.Bottom;
        return null;
    }

    public RectD Moved(RectD start, double dx, double dy)
    {
        var moved = start.OffsetBy(dx, dy);
        var x = Math.Min(Math.Max(moved.MinX, Bounds.MinX), Bounds.MaxX - moved.Width);
        var y = Math.Min(Math.Max(moved.MinY, Bounds.MinY), Bounds.MaxY - moved.Height);
        return moved with { X = x, Y = y };
    }

    public RectD Resized(RectD start, SelectionHandle handle, double dx, double dy)
    {
        double minX = start.MinX, maxX = start.MaxX, minY = start.MinY, maxY = start.MaxY;
        switch (handle)
        {
            case SelectionHandle.TopLeft: minX += dx; minY += dy; break;
            case SelectionHandle.Top: minY += dy; break;
            case SelectionHandle.TopRight: maxX += dx; minY += dy; break;
            case SelectionHandle.Right: maxX += dx; break;
            case SelectionHandle.BottomRight: maxX += dx; maxY += dy; break;
            case SelectionHandle.Bottom: maxY += dy; break;
            case SelectionHandle.BottomLeft: minX += dx; maxY += dy; break;
            case SelectionHandle.Left: minX += dx; break;
        }

        // Dragging past the opposite edge flips the selection instead of collapsing it.
        return Normalized(new RectD(Math.Min(minX, maxX), Math.Min(minY, maxY), Math.Abs(maxX - minX), Math.Abs(maxY - minY)));
    }

    private RectD Normalized(RectD rect)
    {
        if (rect.Standardized.Intersection(Bounds) is not { } clamped) return RectD.Zero;
        var minX = Round(clamped.MinX);
        var minY = Round(clamped.MinY);
        var maxX = Round(clamped.MaxX);
        var maxY = Round(clamped.MaxY);
        return new RectD(minX, minY, maxX - minX, maxY - minY);
    }

    private static double Round(double value) => Math.Round(value, MidpointRounding.AwayFromZero);
}

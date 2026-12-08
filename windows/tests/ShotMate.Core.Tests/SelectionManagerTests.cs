using ShotMate.Core;
using Xunit;

namespace ShotMate.Core.Tests;

public class SelectionManagerTests
{
    private static SelectionManager Create() => new(new RectD(0, 0, 800, 600));

    [Fact]
    public void RectFrom_NormalizesAnyDragDirection()
    {
        var manager = Create();
        Assert.Equal(new RectD(10, 20, 90, 80), manager.RectFrom(new PointD(100, 100), new PointD(10, 20)));
    }

    [Fact]
    public void Set_ClampsToBoundsAndSnapsToWholeUnits()
    {
        var manager = Create();
        manager.Set(new RectD(-20, 10.4, 900, 100));
        Assert.Equal(new RectD(0, 10, 800, 100), manager.Rect);

        manager.Set(new RectD(1.5, 2.5, 10, 10));
        Assert.Equal(new RectD(2, 3, 10, 10), manager.Rect); // halves round away from zero
    }

    [Fact]
    public void Set_DisjointRectBecomesEmpty()
    {
        var manager = Create();
        manager.Set(new RectD(1000, 1000, 50, 50));
        Assert.Equal(RectD.Zero, manager.Rect);
    }

    [Fact]
    public void Bounds_DoNotHaveToStartAtOrigin()
    {
        var manager = new SelectionManager(new RectD(-1920, 0, 1920, 1080));
        Assert.Equal(new RectD(-1920, 0, 100, 100), manager.RectFrom(new PointD(-2500, -10), new PointD(-1820, 100)));
    }

    [Fact]
    public void Moved_StaysInsideBounds()
    {
        var manager = Create();
        var start = new RectD(100, 100, 200, 100);
        Assert.Equal(new RectD(0, 0, 200, 100), manager.Moved(start, -500, -500));
        Assert.Equal(new RectD(600, 500, 200, 100), manager.Moved(start, 5000, 5000));
        Assert.Equal(new RectD(110, 95, 200, 100), manager.Moved(start, 10, -5));
    }

    [Fact]
    public void Resized_MovesOnlyTheDraggedEdges()
    {
        var manager = Create();
        var start = new RectD(100, 100, 200, 100);
        Assert.Equal(new RectD(100, 100, 250, 100), manager.Resized(start, SelectionHandle.Right, 50, 999));
        Assert.Equal(new RectD(100, 90, 200, 110), manager.Resized(start, SelectionHandle.Top, 999, -10));
        Assert.Equal(new RectD(110, 100, 190, 130), manager.Resized(start, SelectionHandle.BottomLeft, 10, 30));
    }

    [Fact]
    public void Resized_FlipsWhenDraggedPastTheOppositeEdge()
    {
        var manager = Create();
        var start = new RectD(100, 100, 200, 100);
        // Right edge dragged 250 units left lands at x = 50, 50 left of the original left edge.
        Assert.Equal(new RectD(50, 100, 50, 100), manager.Resized(start, SelectionHandle.Right, -250, 0));
        Assert.Equal(new RectD(100, 200, 200, 50), manager.Resized(start, SelectionHandle.Top, 0, 150));
    }

    [Fact]
    public void HandleAt_PrefersCornersAndFindsHandles()
    {
        var manager = Create();
        manager.Set(new RectD(100, 100, 200, 100));

        Assert.Equal(SelectionHandle.TopLeft, manager.HandleAt(new PointD(105, 104)));
        Assert.Equal(SelectionHandle.BottomRight, manager.HandleAt(new PointD(300, 200)));
        Assert.Equal(SelectionHandle.Top, manager.HandleAt(new PointD(200, 100)));
        Assert.Null(manager.HandleAt(new PointD(200, 150)));
        Assert.Null(manager.HandleAt(new PointD(50, 50)));
    }

    [Fact]
    public void HandleAt_WholeEdgeIsDraggable()
    {
        var manager = Create();
        manager.Set(new RectD(100, 100, 200, 100));

        Assert.Equal(SelectionHandle.Left, manager.HandleAt(new PointD(102, 150)));
        Assert.Equal(SelectionHandle.Right, manager.HandleAt(new PointD(303, 140)));
        Assert.Equal(SelectionHandle.Top, manager.HandleAt(new PointD(160, 98)));
        Assert.Equal(SelectionHandle.Bottom, manager.HandleAt(new PointD(250, 203)));
        Assert.Null(manager.HandleAt(new PointD(115, 150)));
    }

    [Fact]
    public void HandleAt_UsesGenerousHitSizes()
    {
        var manager = Create();
        manager.Set(new RectD(100, 100, 200, 100));

        Assert.Equal(SelectionHandle.TopLeft, manager.HandleAt(new PointD(110, 106))); // within 12 of the corner
        Assert.Equal(SelectionHandle.Left, manager.HandleAt(new PointD(106, 130)));
        Assert.Null(manager.HandleAt(new PointD(107, 130)));
    }

    [Fact]
    public void FinishCreating_StrayClickRestoresPreviousSelectionOrSelectsEverything()
    {
        var manager = Create();
        var previous = new RectD(100, 100, 200, 100);

        manager.Set(new RectD(50, 50, 2, 2));
        manager.FinishCreating(previous);
        Assert.Equal(previous, manager.Rect);

        manager.Set(new RectD(50, 50, 2, 2));
        manager.FinishCreating(null);
        Assert.Equal(manager.Bounds, manager.Rect);

        manager.Set(new RectD(50, 50, 40, 30));
        manager.FinishCreating(previous);
        Assert.Equal(new RectD(50, 50, 40, 30), manager.Rect);
    }

    [Fact]
    public void HandleAt_NoSelectionNoHandle()
    {
        Assert.Null(Create().HandleAt(new PointD(10, 10)));
    }

    [Fact]
    public void Rect_ContainsIsHalfOpen()
    {
        var rect = new RectD(10, 10, 20, 20);
        Assert.True(rect.Contains(new PointD(10, 10)));
        Assert.False(rect.Contains(new PointD(30, 20)));
    }

    [Fact]
    public void PixelMapping_ScalesRoundsEdgesAndClamps()
    {
        // 125% display: a 100-unit selection stays 125 px wide even when it starts on a fractional pixel.
        Assert.Equal(new PixelRect(4, 8, 125, 250), PixelMapping.SelectionToPixels(new RectD(3, 6, 100, 200), 1.25, 1.25, 1920, 1080));
        Assert.Equal(new PixelRect(0, 0, 200, 100), PixelMapping.SelectionToPixels(new RectD(0, 0, 100, 50), 2, 2, 3000, 2000));
        Assert.Equal(new PixelRect(900, 0, 100, 50), PixelMapping.SelectionToPixels(new RectD(450, -5, 100, 30), 2, 2, 1000, 50));
        Assert.Null(PixelMapping.SelectionToPixels(new RectD(10, 10, 0, 40), 2, 2, 1000, 1000));
        Assert.Null(PixelMapping.SelectionToPixels(new RectD(2000, 0, 10, 10), 1, 1, 1000, 1000));
    }

    [Fact]
    public void ToolbarPlacement_PrefersBelowAndKeepsMarginFromEdge()
    {
        var bounds = new RectD(0, 0, 1000, 800);
        var toolbar = new SizeD(400, 40);

        var below = ToolbarPlacement.Compute(new RectD(100, 100, 300, 200), toolbar, bounds);
        Assert.Equal(new PointD(ToolbarPlacement.Margin, 308), below); // right edge would sit at x = 0, so it is clamped to the margin
    }

    [Fact]
    public void ToolbarPlacement_RightAlignsAndClampsToScreen()
    {
        var bounds = new RectD(0, 0, 1000, 800);
        var toolbar = new SizeD(400, 40);

        var wide = ToolbarPlacement.Compute(new RectD(100, 100, 600, 200), toolbar, bounds);
        Assert.Equal(new PointD(300, 308), wide);

        var above = ToolbarPlacement.Compute(new RectD(100, 700, 600, 90), toolbar, bounds);
        Assert.Equal(new PointD(300, 652), above);

        var inside = ToolbarPlacement.Compute(new RectD(0, 0, 1000, 800), toolbar, bounds);
        Assert.Equal(new PointD(592, 752), inside);
    }
}

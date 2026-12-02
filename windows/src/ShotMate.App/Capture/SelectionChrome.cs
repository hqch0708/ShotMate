using System.Globalization;
using System.Windows;
using System.Windows.Media;
using ShotMate.Core;

namespace ShotMate.Capture;

/// <summary>Draws the dimmed backdrop, selection border, resize handles and size badge.</summary>
internal sealed class SelectionChrome : FrameworkElement
{
    private static readonly Brush DimBrush = Frozen(new SolidColorBrush(Color.FromArgb(0x52, 0, 0, 0)));
    private static readonly Brush BadgeBrush = Frozen(new SolidColorBrush(Color.FromArgb(0xB8, 0, 0, 0)));
    private static readonly Pen OutlinePen = new(Frozen(new SolidColorBrush(Color.FromArgb(0x59, 0, 0, 0))), 1);
    private static readonly Pen BorderPen = new(Brushes.White, 1);
    private static readonly Pen HandlePen = new(Frozen(new SolidColorBrush(Color.FromArgb(0x4D, 0, 0, 0))), 1);
    private static readonly Typeface BadgeTypeface = new(new FontFamily("Segoe UI"), FontStyles.Normal, FontWeights.Medium, FontStretches.Normal);

    private RectD? selection;
    private bool showsHandles;
    private double pixelsPerUnitX = 1;
    private double pixelsPerUnitY = 1;

    static SelectionChrome()
    {
        OutlinePen.Freeze();
        BorderPen.Freeze();
        HandlePen.Freeze();
    }

    public SelectionChrome()
    {
        IsHitTestVisible = false;
    }

    public RectD? Selection
    {
        get => selection;
        set
        {
            selection = value;
            InvalidateVisual();
        }
    }

    public bool ShowsHandles
    {
        get => showsHandles;
        set
        {
            showsHandles = value;
            InvalidateVisual();
        }
    }

    /// <summary>Physical pixels per layout unit, so the badge reports the size of the saved image.</summary>
    public void SetPixelScale(double x, double y)
    {
        pixelsPerUnitX = x;
        pixelsPerUnitY = y;
        InvalidateVisual();
    }

    private static T Frozen<T>(T freezable) where T : Freezable
    {
        freezable.Freeze();
        return freezable;
    }

    protected override void OnRender(DrawingContext context)
    {
        var bounds = new Rect(0, 0, ActualWidth, ActualHeight);
        if (selection is not { Width: > 0, Height: > 0 } sel)
        {
            context.DrawRectangle(DimBrush, null, bounds);
            return;
        }

        var selRect = new Rect(sel.X, sel.Y, sel.Width, sel.Height);
        var dim = new CombinedGeometry(GeometryCombineMode.Exclude, new RectangleGeometry(bounds), new RectangleGeometry(selRect));
        context.DrawGeometry(DimBrush, null, dim);

        // A thin dark outline under a white line keeps the border visible on any background.
        var outer = selRect;
        outer.Inflate(1.5, 1.5);
        context.DrawRectangle(null, OutlinePen, outer);
        var border = selRect;
        border.Inflate(0.5, 0.5);
        context.DrawRectangle(null, BorderPen, border);

        if (showsHandles) DrawHandles(context, sel);
        DrawSizeBadge(context, sel, bounds);
    }

    private static void DrawHandles(DrawingContext context, RectD rect)
    {
        const double size = 8;
        foreach (var handle in SelectionHandles.All)
        {
            if (!handle.IsCorner() && (rect.Width < 40 || rect.Height < 40)) continue;
            var p = handle.PointIn(rect);
            context.DrawEllipse(Brushes.White, HandlePen, new Point(p.X, p.Y), size / 2, size / 2);
        }
    }

    private void DrawSizeBadge(DrawingContext context, RectD rect, Rect bounds)
    {
        var pixels = PixelMapping.SelectionToPixels(rect, pixelsPerUnitX, pixelsPerUnitY, int.MaxValue, int.MaxValue);
        var width = pixels?.Width ?? (int)rect.Width;
        var height = pixels?.Height ?? (int)rect.Height;

        var text = new FormattedText(
            $"{width} × {height}",
            CultureInfo.CurrentUICulture,
            FlowDirection.LeftToRight,
            BadgeTypeface,
            12,
            Brushes.White,
            VisualTreeHelper.GetDpi(this).PixelsPerDip);

        var badgeWidth = Math.Ceiling(text.WidthIncludingTrailingWhitespace) + 12;
        var badgeHeight = Math.Ceiling(text.Height) + 6;

        var x = rect.MinX;
        var y = rect.MinY - badgeHeight - 6;
        if (y < bounds.Top + 4)
        {
            y = rect.MinY + 6;
            x = rect.MinX + 6;
        }
        x = Math.Min(Math.Max(x, bounds.Left + 4), bounds.Right - badgeWidth - 4);

        context.DrawRoundedRectangle(BadgeBrush, null, new Rect(x, y, badgeWidth, badgeHeight), 5, 5);
        context.DrawText(text, new Point(x + 6, y + 3));
    }
}

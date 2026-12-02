namespace ShotMate.Core;

public static class ToolbarPlacement
{
    public const double Margin = 8;

    /// <summary>
    /// Top-left position for the floating toolbar: below the selection if it fits, else above,
    /// else inside its bottom edge. Right-aligned to the selection and kept on screen.
    /// </summary>
    public static PointD Compute(RectD selection, SizeD toolbar, RectD bounds)
    {
        double y;
        if (selection.MaxY + Margin + toolbar.Height <= bounds.MaxY - Margin)
        {
            y = selection.MaxY + Margin;
        }
        else if (selection.MinY - Margin - toolbar.Height >= bounds.MinY + Margin)
        {
            y = selection.MinY - Margin - toolbar.Height;
        }
        else
        {
            y = selection.MaxY - Margin - toolbar.Height;
        }

        var x = Math.Min(Math.Max(selection.MaxX - toolbar.Width, bounds.MinX + Margin), bounds.MaxX - toolbar.Width - Margin);
        return new PointD(x, y);
    }
}

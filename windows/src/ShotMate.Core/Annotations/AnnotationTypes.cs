namespace ShotMate.Core.Annotations;

public readonly record struct RgbColor(byte R, byte G, byte B);

public sealed record AnnotationStyle(RgbColor Color, double LineWidth, double FontSize);

public enum AnnotationTool { Pen, Arrow, Rectangle, Text }

public static class AnnotationTools
{
    public static string Title(this AnnotationTool tool) => tool switch
    {
        AnnotationTool.Pen => "Pen",
        AnnotationTool.Arrow => "Arrow",
        AnnotationTool.Rectangle => "Rectangle",
        _ => "Text",
    };

    /// <summary>Single-key shortcut inside capture mode.</summary>
    public static char Key(this AnnotationTool tool) => tool switch
    {
        AnnotationTool.Pen => 'P',
        AnnotationTool.Arrow => 'A',
        AnnotationTool.Rectangle => 'R',
        _ => 'T',
    };

    public static AnnotationTool? FromKey(char key)
    {
        foreach (var tool in Enum.GetValues<AnnotationTool>())
        {
            if (tool.Key() == char.ToUpperInvariant(key)) return tool;
        }
        return null;
    }
}

public enum AnnotationColor { Red, Yellow, Green, Blue, Black, White }

public static class AnnotationColors
{
    public static RgbColor Rgb(this AnnotationColor color) => color switch
    {
        AnnotationColor.Red => new RgbColor(255, 59, 48),
        AnnotationColor.Yellow => new RgbColor(255, 204, 0),
        AnnotationColor.Green => new RgbColor(51, 199, 89),
        AnnotationColor.Blue => new RgbColor(10, 132, 255),
        AnnotationColor.Black => new RgbColor(26, 26, 26),
        _ => new RgbColor(255, 255, 255),
    };
}

public enum LineWeight { Thin, Medium, Thick }

public static class LineWeights
{
    public static double LineWidth(this LineWeight weight) => weight switch
    {
        LineWeight.Thin => 2,
        LineWeight.Medium => 4,
        _ => 7,
    };

    public static double FontSize(this LineWeight weight) => weight switch
    {
        LineWeight.Thin => 16,
        LineWeight.Medium => 22,
        _ => 30,
    };

    public static string Title(this LineWeight weight) => weight switch
    {
        LineWeight.Thin => "Thin",
        LineWeight.Medium => "Medium",
        _ => "Thick",
    };

    /// <summary>Cycles thin → medium → thick → thin.</summary>
    public static LineWeight Next(this LineWeight weight) =>
        weight == LineWeight.Thick ? LineWeight.Thin : weight + 1;

    public static AnnotationStyle Style(this LineWeight weight, AnnotationColor color) =>
        new(color.Rgb(), weight.LineWidth(), weight.FontSize());
}

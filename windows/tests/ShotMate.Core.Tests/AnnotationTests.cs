using ShotMate.Core;
using ShotMate.Core.Annotations;
using Xunit;

namespace ShotMate.Core.Tests;

public class AnnotationTests
{
    private static readonly AnnotationStyle Style = LineWeight.Medium.Style(AnnotationColor.Red);

    [Fact]
    public void StyleTablesMatchTheMacApp()
    {
        Assert.Equal(new[] { 2.0, 4.0, 7.0 }, Enum.GetValues<LineWeight>().Select(w => w.LineWidth()));
        Assert.Equal(new[] { 16.0, 22.0, 30.0 }, Enum.GetValues<LineWeight>().Select(w => w.FontSize()));
        Assert.Equal(new RgbColor(255, 59, 48), AnnotationColor.Red.Rgb());
        Assert.Equal(new RgbColor(255, 255, 255), AnnotationColor.White.Rgb());
        Assert.Equal(LineWeight.Thin, LineWeight.Thick.Next());
        Assert.Equal(LineWeight.Thick, LineWeight.Medium.Next());
    }

    [Fact]
    public void ToolKeysAreCaseInsensitive()
    {
        Assert.Equal(AnnotationTool.Pen, AnnotationTools.FromKey('p'));
        Assert.Equal(AnnotationTool.Text, AnnotationTools.FromKey('T'));
        Assert.Null(AnnotationTools.FromKey('x'));
    }

    [Fact]
    public void ArrowShorterThanFourIsEmpty()
    {
        Assert.True(new ArrowAnnotation(new PointD(0, 0), new PointD(3, 0), Style).IsEmpty);
        Assert.False(new ArrowAnnotation(new PointD(0, 0), new PointD(4, 0), Style).IsEmpty);
    }

    [Fact]
    public void ArrowHeadScalesWithLineWidthAndNeverExceedsTheArrow()
    {
        var thin = ArrowShape.Compute(new PointD(0, 0), new PointD(100, 0), 2)!;
        var thick = ArrowShape.Compute(new PointD(0, 0), new PointD(100, 0), 7)!;
        Assert.Equal(13, thin.HeadLength, 6);
        Assert.Equal(30.5, thick.HeadLength, 6);

        var tiny = ArrowShape.Compute(new PointD(0, 0), new PointD(5, 0), 7)!;
        Assert.Equal(5, tiny.HeadLength, 6);
        Assert.False(tiny.DrawShaft);
    }

    [Fact]
    public void ArrowGeometryPointsRightForAHorizontalArrow()
    {
        var shape = ArrowShape.Compute(new PointD(0, 0), new PointD(100, 0), 4)!;
        // headLength = 4 * 3.5 + 6 = 20, half width = 11
        Assert.Equal(20, shape.HeadLength, 6);
        Assert.Equal(new PointD(100, 0), shape.Tip);
        Assert.Equal(80, shape.HeadLeft.X, 6);
        Assert.Equal(-11, shape.HeadLeft.Y, 6);
        Assert.Equal(80, shape.HeadRight.X, 6);
        Assert.Equal(11, shape.HeadRight.Y, 6);
        Assert.Equal(88, shape.ShaftEnd.X, 6); // ends inside the head, 60% of its length from the tip
        Assert.Equal(2, shape.HeadStrokeWidth, 6);
        Assert.True(shape.DrawShaft);
    }

    [Fact]
    public void ArrowWithoutLengthHasNoShape()
    {
        Assert.Null(ArrowShape.Compute(new PointD(5, 5), new PointD(5.5, 5), 4));
    }

    [Fact]
    public void RectangleEmptinessAndCornerRadius()
    {
        Assert.True(new RectangleAnnotation(new PointD(0, 0), new PointD(2, 2), Style).IsEmpty);
        Assert.False(new RectangleAnnotation(new PointD(0, 0), new PointD(2, 40), Style).IsEmpty);

        var wide = new RectangleAnnotation(new PointD(100, 100), new PointD(0, 50), Style); // dragged up-left
        Assert.Equal(new RectD(0, 50, 100, 50), wide.Rect);
        Assert.Equal(4, wide.CornerRadius);

        var sliver = new RectangleAnnotation(new PointD(0, 0), new PointD(50, 3), Style);
        Assert.Equal(1.5, sliver.CornerRadius);
    }

    [Fact]
    public void TextIsEmptyWhenBlank()
    {
        Assert.True(new TextAnnotation("", PointD.Zero, Style).IsEmpty);
        Assert.True(new TextAnnotation("  \t ", PointD.Zero, Style).IsEmpty);
        Assert.False(new TextAnnotation(" hi ", PointD.Zero, Style).IsEmpty);
    }

    [Fact]
    public void PenSkipsPointsCloserThanTheMinimumDistance()
    {
        var pen = new PenAnnotation(new PointD(0, 0), Style);
        pen.Add(new PointD(0.5, 0));
        pen.Add(new PointD(0.75, 0));
        pen.Add(new PointD(1, 0.2));
        Assert.Equal(2, pen.Points.Count);
        Assert.False(pen.IsEmpty);
    }

    [Fact]
    public void PenCurvesRunThroughSegmentMidpoints()
    {
        var pen = new PenAnnotation(new PointD(0, 0), Style);
        pen.Add(new PointD(10, 0));
        pen.Add(new PointD(10, 10));

        var curves = pen.Curves().ToList();
        Assert.Equal(2, curves.Count);
        Assert.Equal((new PointD(0, 0), new PointD(5, 0)), curves[0]);
        Assert.Equal((new PointD(10, 0), new PointD(10, 5)), curves[1]);
    }

    [Fact]
    public void DocumentKeepsOnlyIntentionalMarksAndUndoesInOrder()
    {
        var document = new AnnotationDocument();

        document.Begin(AnnotationTool.Arrow, new PointD(10, 10), Style);
        document.Update(new PointD(11, 10));
        document.End();
        Assert.False(document.HasAnnotations); // stray click

        document.Begin(AnnotationTool.Rectangle, new PointD(10, 10), Style);
        document.Update(new PointD(60, 40));
        document.End();
        document.Begin(AnnotationTool.Pen, new PointD(5, 5), Style); // a click draws a dot
        document.End();
        document.Add(new TextAnnotation("   ", PointD.Zero, Style));
        document.Add(new TextAnnotation("note", new PointD(1, 1), Style));
        Assert.Equal(3, document.Annotations.Count);
        Assert.Null(document.InProgress);

        Assert.True(document.Undo());
        Assert.IsType<PenAnnotation>(document.Annotations[^1]);
        Assert.True(document.Undo());
        Assert.True(document.Undo());
        Assert.False(document.Undo());
        Assert.False(document.HasAnnotations);
    }

    [Fact]
    public void BeginningTheTextToolDrawsNothing()
    {
        var document = new AnnotationDocument();
        document.Begin(AnnotationTool.Text, new PointD(1, 1), Style);
        Assert.Null(document.InProgress);
    }
}

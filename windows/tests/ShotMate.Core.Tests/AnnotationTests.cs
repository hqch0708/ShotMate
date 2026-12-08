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

    [Fact]
    public void RectangleHitsOnlyNearTheStroke()
    {
        var rectangle = new RectangleAnnotation(new PointD(100, 100), new PointD(200, 180), Style);

        Assert.True(rectangle.Hit(new PointD(100, 140), 8));
        Assert.True(rectangle.Hit(new PointD(108, 140), 8)); // within tolerance plus half the line width
        Assert.False(rectangle.Hit(new PointD(150, 140), 8)); // empty interior
        Assert.False(rectangle.Hit(new PointD(50, 50), 8));
    }

    [Fact]
    public void RectangleCornerHandleKeepsTheOppositeCornerFixed()
    {
        var rectangle = new RectangleAnnotation(new PointD(100, 100), new PointD(200, 180), Style);
        Assert.Equal(4, rectangle.Handles.Count);
        Assert.Equal(new PointD(150, 100), rectangle.MoveHandle);

        var reshaped = Assert.IsType<RectangleAnnotation>(rectangle.MovingHandle(0, new PointD(120, 90)));
        Assert.Equal(new RectD(120, 90, 80, 90), reshaped.Rect);

        var dragged = Assert.IsType<RectangleAnnotation>(rectangle.MovingHandle(2, new PointD(50, 60)));
        Assert.Equal(new RectD(50, 60, 50, 40), dragged.Rect);
    }

    [Fact]
    public void ArrowHandlesMoveHandleAndTranslation()
    {
        var arrow = new ArrowAnnotation(new PointD(0, 0), new PointD(100, 0), Style);
        Assert.Equal(new[] { new PointD(0, 0), new PointD(100, 0) }, arrow.Handles);
        Assert.Equal(new PointD(50, 0), arrow.MoveHandle);
        Assert.True(arrow.Hit(new PointD(50, 9), 8));
        Assert.False(arrow.Hit(new PointD(50, 20), 8));

        var moved = Assert.IsType<ArrowAnnotation>(arrow.Translated(new SizeD(10, 5)));
        Assert.Equal(new PointD(10, 5), moved.Start);
        Assert.Equal(new PointD(110, 5), moved.End);
        Assert.Equal(new PointD(60, 5), moved.MoveHandle);

        var reshaped = Assert.IsType<ArrowAnnotation>(arrow.MovingHandle(1, new PointD(0, 50)));
        Assert.Equal(new PointD(0, 0), reshaped.Start);
        Assert.Equal(new PointD(0, 50), reshaped.End);
    }

    [Fact]
    public void PenAndTextCanOnlyBeMoved()
    {
        var pen = new PenAnnotation(new PointD(0, 0), Style);
        pen.Add(new PointD(10, 0));
        pen.Add(new PointD(20, 0));
        Assert.Empty(pen.Handles);
        Assert.Equal(new PointD(10, 0), pen.MoveHandle);
        Assert.True(pen.Hit(new PointD(15, 8), 8));

        var movedPen = Assert.IsType<PenAnnotation>(pen.Translated(new SizeD(0, 30)));
        Assert.Equal(new PointD(10, 30), movedPen.MoveHandle);
        Assert.Equal(3, pen.Points.Count);

        var text = new TextAnnotation("hi", new PointD(10, 10), Style, new SizeD(30, 20));
        Assert.Empty(text.Handles);
        Assert.Null(text.MoveHandle);
        Assert.True(text.Hit(new PointD(45, 35), 8));
        Assert.False(text.Hit(new PointD(60, 35), 8));
        Assert.Equal(new RectD(15, 10, 30, 20), text.Translated(new SizeD(5, 0)).Bounds);
    }

    [Fact]
    public void DocumentTracksTheSelectedAnnotation()
    {
        var document = new AnnotationDocument();
        document.Begin(AnnotationTool.Rectangle, new PointD(10, 10), Style);
        document.Update(new PointD(60, 40));
        document.End();
        Assert.Equal(0, document.SelectedIndex);

        document.Add(new TextAnnotation("note", new PointD(100, 100), Style, new SizeD(40, 20)));
        Assert.Equal(1, document.SelectedIndex);
        Assert.Equal(1, document.HitAnnotation(new PointD(110, 105)));
        Assert.Null(document.HitAnnotation(new PointD(300, 300)));

        document.Select(0);
        Assert.Equal(2, document.HandleAt(new PointD(62, 38)));
        Assert.True(document.IsOnMoveHandle(new PointD(35, 12)));

        document.Begin(AnnotationTool.Pen, new PointD(0, 0), Style);
        Assert.Null(document.SelectedIndex);

        document.End();
        Assert.Equal(2, document.SelectedIndex); // a click draws a dot

        document.DeleteSelected();
        Assert.Equal(2, document.Annotations.Count);
        Assert.Null(document.SelectedIndex);

        document.Select(0);
        document.Undo();
        Assert.Null(document.SelectedIndex);
    }
}

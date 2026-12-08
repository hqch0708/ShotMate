namespace ShotMate.Core.Annotations;

/// <summary>The marks made during one capture, including the stroke currently being drawn.</summary>
public sealed class AnnotationDocument
{
    public const double HitTolerance = 8;
    public const double HandleHitRadius = 10;

    private readonly List<Annotation> annotations = [];

    public IReadOnlyList<Annotation> Annotations => annotations;

    public Annotation? InProgress { get; private set; }

    public bool HasAnnotations => annotations.Count > 0;

    public int? SelectedIndex { get; private set; }

    public Annotation? Selected => SelectedIndex is { } index ? annotations[index] : null;

    /// <summary>Topmost annotation under the point.</summary>
    public int? HitAnnotation(PointD point)
    {
        for (var index = annotations.Count - 1; index >= 0; index--)
        {
            if (annotations[index].Hit(point, HitTolerance)) return index;
        }
        return null;
    }

    public void Select(int? index) => SelectedIndex = index;

    /// <summary>Index of the selected annotation's reshape handle under the point.</summary>
    public int? HandleAt(PointD point)
    {
        if (Selected is not { } annotation) return null;
        var handles = annotation.Handles;
        for (var index = 0; index < handles.Count; index++)
        {
            if (handles[index].DistanceTo(point) <= HandleHitRadius) return index;
        }
        return null;
    }

    public bool IsOnMoveHandle(PointD point) =>
        Selected?.MoveHandle is { } handle && handle.DistanceTo(point) <= HandleHitRadius;

    public void Replace(int index, Annotation annotation)
    {
        if (index >= 0 && index < annotations.Count) annotations[index] = annotation;
    }

    public void DeleteSelected()
    {
        if (SelectedIndex is not { } index) return;
        annotations.RemoveAt(index);
        SelectedIndex = null;
    }

    public void Begin(AnnotationTool tool, PointD point, AnnotationStyle style)
    {
        SelectedIndex = null;
        InProgress = tool switch
        {
            AnnotationTool.Pen => new PenAnnotation(point, style),
            AnnotationTool.Arrow => new ArrowAnnotation(point, point, style),
            AnnotationTool.Rectangle => new RectangleAnnotation(point, point, style),
            _ => null,
        };
    }

    public void Update(PointD point)
    {
        switch (InProgress)
        {
            case PenAnnotation pen: pen.Add(point); break;
            case ArrowAnnotation arrow: arrow.End = point; break;
            case RectangleAnnotation rectangle: rectangle.End = point; break;
        }
    }

    public void End()
    {
        if (InProgress is { IsEmpty: false } annotation)
        {
            annotations.Add(annotation);
            SelectedIndex = annotations.Count - 1;
        }
        InProgress = null;
    }

    public void Add(Annotation annotation)
    {
        if (annotation.IsEmpty) return;
        annotations.Add(annotation);
        SelectedIndex = annotations.Count - 1;
    }

    public bool Undo()
    {
        if (annotations.Count == 0) return false;
        annotations.RemoveAt(annotations.Count - 1);
        SelectedIndex = null;
        return true;
    }
}

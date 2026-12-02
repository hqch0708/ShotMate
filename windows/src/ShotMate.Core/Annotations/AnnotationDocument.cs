namespace ShotMate.Core.Annotations;

/// <summary>The marks made during one capture, including the stroke currently being drawn.</summary>
public sealed class AnnotationDocument
{
    private readonly List<Annotation> annotations = [];

    public IReadOnlyList<Annotation> Annotations => annotations;

    public Annotation? InProgress { get; private set; }

    public bool HasAnnotations => annotations.Count > 0;

    public void Begin(AnnotationTool tool, PointD point, AnnotationStyle style)
    {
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
        if (InProgress is { IsEmpty: false } annotation) annotations.Add(annotation);
        InProgress = null;
    }

    public void Add(Annotation annotation)
    {
        if (!annotation.IsEmpty) annotations.Add(annotation);
    }

    public bool Undo()
    {
        if (annotations.Count == 0) return false;
        annotations.RemoveAt(annotations.Count - 1);
        return true;
    }
}

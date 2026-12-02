using ShotMate.Core.Annotations;
using ShotMate.Settings;

namespace ShotMate.Marks;

/// <summary>Toolbar state shared by every screen's overlay during one capture.</summary>
internal sealed class AnnotationToolState
{
    private AnnotationTool? tool;
    private AnnotationColor color = Preferences.Current.AnnotationColor;
    private LineWeight weight = Preferences.Current.LineWeight;
    private bool canUndo;

    public event Action? Changed;

    /// <summary>Raised only when the active tool changes.</summary>
    public event Action? ToolChanged;

    public AnnotationTool? Tool
    {
        get => tool;
        set
        {
            if (tool == value) return;
            tool = value;
            ToolChanged?.Invoke();
            Changed?.Invoke();
        }
    }

    public AnnotationColor Color
    {
        get => color;
        set
        {
            if (color == value) return;
            color = value;
            Preferences.Current.AnnotationColor = value;
            Preferences.Save();
            Changed?.Invoke();
        }
    }

    public LineWeight Weight
    {
        get => weight;
        set
        {
            if (weight == value) return;
            weight = value;
            Preferences.Current.LineWeight = value;
            Preferences.Save();
            Changed?.Invoke();
        }
    }

    public bool CanUndo
    {
        get => canUndo;
        set
        {
            if (canUndo == value) return;
            canUndo = value;
            Changed?.Invoke();
        }
    }

    public AnnotationStyle Style => Weight.Style(Color);
}

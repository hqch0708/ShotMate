using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;
using ShotMate.Core;
using ShotMate.Core.Annotations;
using ShotMate.Marks;

namespace ShotMate.Capture;

/// <summary>
/// A small clickable surface for the toolbar. It never takes keyboard focus (and handles the mouse
/// in the preview phase), so clicking it doesn't disturb a text annotation being typed.
/// </summary>
internal class ToolbarButton : Border
{
    private static readonly Brush HoverBrush = Frozen(new SolidColorBrush(Color.FromArgb(0x26, 255, 255, 255)));
    private static readonly Brush SelectedBrush = Frozen(new SolidColorBrush(Color.FromRgb(0x00, 0x78, 0xD4)));

    private bool pressed;
    private bool isSelected;
    private bool isEnabled = true;

    public ToolbarButton(UIElement content, string toolTip, double width = 28)
    {
        Width = width;
        Height = 28;
        CornerRadius = new CornerRadius(7);
        Background = Brushes.Transparent;
        Child = content;
        ToolTip = toolTip;
        Focusable = false;
        Cursor = Cursors.Arrow;
        Margin = new Thickness(1, 0, 1, 0);
    }

    public event Action? Clicked;

    public bool IsSelected
    {
        get => isSelected;
        set
        {
            isSelected = value;
            UpdateBackground();
        }
    }

    public bool IsActionEnabled
    {
        get => isEnabled;
        set
        {
            isEnabled = value;
            Opacity = value ? 1 : 0.35;
            UpdateBackground();
        }
    }

    protected static T Frozen<T>(T freezable) where T : Freezable
    {
        freezable.Freeze();
        return freezable;
    }

    protected virtual Brush IdleBackground => Brushes.Transparent;

    protected virtual Brush HoverBackground => HoverBrush;

    protected void UpdateBackground()
    {
        Background = isSelected ? SelectedBrush
            : isEnabled && IsMouseOver ? HoverBackground
            : IdleBackground;
    }

    protected override void OnMouseEnter(MouseEventArgs e)
    {
        base.OnMouseEnter(e);
        UpdateBackground();
    }

    protected override void OnMouseLeave(MouseEventArgs e)
    {
        base.OnMouseLeave(e);
        UpdateBackground();
    }

    protected override void OnPreviewMouseLeftButtonDown(MouseButtonEventArgs e)
    {
        e.Handled = true;
        if (!isEnabled) return;
        pressed = true;
        CaptureMouse();
    }

    protected override void OnPreviewMouseLeftButtonUp(MouseButtonEventArgs e)
    {
        e.Handled = true;
        if (!pressed) return;
        pressed = false;
        ReleaseMouseCapture();
        if (IsMouseOver) Clicked?.Invoke();
    }

    /// <summary>A white stroke icon drawn on a 24×24 grid.</summary>
    public static UIElement Icon(string pathData, Brush? stroke = null, double size = 16)
    {
        var path = new Path
        {
            Data = Geometry.Parse(pathData),
            Stroke = stroke ?? Brushes.White,
            StrokeThickness = 1.8,
            StrokeStartLineCap = PenLineCap.Round,
            StrokeEndLineCap = PenLineCap.Round,
            StrokeLineJoin = PenLineJoin.Round,
        };
        var canvas = new Canvas { Width = 24, Height = 24, Children = { path } };
        return new Viewbox { Width = size, Height = size, Child = canvas, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
    }
}

internal sealed class ColorSwatch : ToolbarButton
{
    private readonly Ellipse ring;

    public ColorSwatch(AnnotationColor color)
        : base(Build(color, out var ring), color.ToString(), width: 22)
    {
        this.ring = ring;
        Height = 22;
        CornerRadius = new CornerRadius(11);
    }

    public bool IsCurrent
    {
        set => ring.Stroke = value ? new SolidColorBrush(Color.FromRgb(0x4C, 0xA3, 0xFF)) : Brushes.Transparent;
    }

    private static UIElement Build(AnnotationColor color, out Ellipse ring)
    {
        var rgb = AnnotationDrawing.ToColor(color.Rgb());
        ring = new Ellipse { Width = 20, Height = 20, StrokeThickness = 2, Stroke = Brushes.Transparent };
        var dot = new Ellipse
        {
            Width = 14,
            Height = 14,
            Fill = new SolidColorBrush(rgb),
            Stroke = new SolidColorBrush(Color.FromArgb(0x66, 255, 255, 255)),
            StrokeThickness = 0.5,
        };
        return new Grid { Children = { ring, dot } };
    }
}

/// <summary>The floating bar shown next to the selection.</summary>
internal sealed class CaptureToolbar : Border
{
    private const string PenIcon = "M4 20 L5 15 L16 4 L20 8 L9 19 Z M14 6 L18 10";
    private const string ArrowIcon = "M5 19 L19 5 M9 5 H19 V15";
    private const string RectangleIcon = "M6 5 H18 A2 2 0 0 1 20 7 V17 A2 2 0 0 1 18 19 H6 A2 2 0 0 1 4 17 V7 A2 2 0 0 1 6 5 Z";
    private const string TextIcon = "M5 6 V4 H19 V6 M12 4 V20 M9 20 H15";
    private const string UndoIcon = "M8 6 L3 11 L8 16 M3 11 H14 A5 5 0 0 1 14 21 H8";
    private const string CancelIcon = "M6 6 L18 18 M18 6 L6 18";
    private const string SaveIcon = "M12 4 V15 M7 10 L12 15 L17 10 M5 20 H19";
    private const string CopyIcon = "M9 9 H19 V20 H9 Z M5 15 V4 H15";

    private readonly AnnotationToolState state;
    private readonly Dictionary<AnnotationTool, ToolbarButton> toolButtons = [];
    private readonly Dictionary<AnnotationColor, ColorSwatch> swatches = [];
    private readonly ToolbarButton undoButton;
    private readonly Border weightBar;
    private readonly ToolbarButton weightButton;

    public CaptureToolbar(AnnotationToolState state, AfterCaptureAction primaryAction, Action onUndo, Action onCancel, Action onSave, Action onPrimary)
    {
        this.state = state;

        Background = new SolidColorBrush(Color.FromArgb(0xF2, 0x24, 0x24, 0x26));
        BorderBrush = new SolidColorBrush(Color.FromArgb(0x40, 255, 255, 255));
        BorderThickness = new Thickness(1);
        CornerRadius = new CornerRadius(11);
        Padding = new Thickness(5);
        Cursor = Cursors.Arrow;
        Focusable = false;
        SnapsToDevicePixels = true;
        TextElement.SetForeground(this, Brushes.White);

        var row = new StackPanel { Orientation = Orientation.Horizontal };

        foreach (var tool in Enum.GetValues<AnnotationTool>())
        {
            var icon = tool switch
            {
                AnnotationTool.Pen => PenIcon,
                AnnotationTool.Arrow => ArrowIcon,
                AnnotationTool.Rectangle => RectangleIcon,
                _ => TextIcon,
            };
            var captured = tool;
            var button = new ToolbarButton(ToolbarButton.Icon(icon), $"{tool.Title()} ({tool.Key()})");
            button.Clicked += () => state.Tool = state.Tool == captured ? null : captured;
            toolButtons[tool] = button;
            row.Children.Add(button);
        }

        row.Children.Add(Divider());

        var swatchPanel = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(4, 0, 4, 0), VerticalAlignment = VerticalAlignment.Center };
        foreach (var color in Enum.GetValues<AnnotationColor>())
        {
            var captured = color;
            var swatch = new ColorSwatch(color);
            swatch.Clicked += () => state.Color = captured;
            swatches[color] = swatch;
            swatchPanel.Children.Add(swatch);
        }
        row.Children.Add(swatchPanel);

        weightBar = new Border { Width = 16, VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = HorizontalAlignment.Center };
        weightButton = new ToolbarButton(weightBar, "Thickness");
        weightButton.Clicked += () => state.Weight = state.Weight.Next();
        row.Children.Add(weightButton);

        row.Children.Add(Divider());

        undoButton = new ToolbarButton(ToolbarButton.Icon(UndoIcon), "Undo (Ctrl+Z)");
        undoButton.Clicked += onUndo;
        row.Children.Add(undoButton);

        var cancelButton = new ToolbarButton(ToolbarButton.Icon(CancelIcon), "Cancel (Esc)");
        cancelButton.Clicked += onCancel;
        row.Children.Add(cancelButton);

        var saveButton = new ToolbarButton(ToolbarButton.Icon(SaveIcon), "Save As… (Ctrl+S)");
        saveButton.Clicked += onSave;
        row.Children.Add(saveButton);

        row.Children.Add(PrimaryButton(primaryAction, onPrimary));

        Child = row;
        state.Changed += Refresh;
        Refresh();
    }

    /// <summary>Clicks on the bar's padding or dividers must not fall through and start a new selection.</summary>
    protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
    {
        e.Handled = true;
        base.OnMouseLeftButtonDown(e);
    }

    /// <summary>Stops listening to the shared state once this toolbar's overlay is gone.</summary>
    public void Detach() => state.Changed -= Refresh;

    private void Refresh()
    {
        foreach (var (tool, button) in toolButtons) button.IsSelected = state.Tool == tool;
        foreach (var (color, swatch) in swatches) swatch.IsCurrent = state.Color == color;

        weightBar.Height = state.Weight.LineWidth() + 1;
        weightBar.CornerRadius = new CornerRadius(weightBar.Height / 2);
        weightBar.Background = new SolidColorBrush(AnnotationDrawing.ToColor(state.Color.Rgb()));
        weightBar.BorderBrush = new SolidColorBrush(Color.FromArgb(0x66, 255, 255, 255));
        weightBar.BorderThickness = new Thickness(0.5);
        weightButton.ToolTip = $"Thickness: {state.Weight.Title()}";

        undoButton.IsActionEnabled = state.CanUndo;
    }

    private static UIElement Divider() => new Border
    {
        Width = 1,
        Height = 18,
        Margin = new Thickness(4, 0, 4, 0),
        Background = new SolidColorBrush(Color.FromArgb(0x33, 255, 255, 255)),
        VerticalAlignment = VerticalAlignment.Center,
    };

    private static ToolbarButton PrimaryButton(AfterCaptureAction action, Action onPrimary)
    {
        var label = new TextBlock
        {
            Text = action.ButtonTitle(),
            FontSize = 12,
            FontWeight = FontWeights.SemiBold,
            Foreground = Brushes.White,
            VerticalAlignment = VerticalAlignment.Center,
            Margin = new Thickness(5, 0, 0, 0),
        };
        var content = new StackPanel
        {
            Orientation = Orientation.Horizontal,
            Margin = new Thickness(11, 0, 11, 0),
            Children = { ToolbarButton.Icon(action == AfterCaptureAction.Save ? SaveIcon : CopyIcon, size: 14), label },
        };

        var button = new PrimaryToolbarButton(content, $"{action.ButtonTitle()} (Enter)");
        button.Clicked += onPrimary;
        return button;
    }

    private sealed class PrimaryToolbarButton : ToolbarButton
    {
        private static readonly Brush Accent = Frozen(new SolidColorBrush(Color.FromRgb(0x00, 0x78, 0xD4)));
        private static readonly Brush AccentHover = Frozen(new SolidColorBrush(Color.FromRgb(0x2B, 0x8D, 0xDE)));

        public PrimaryToolbarButton(UIElement content, string toolTip) : base(content, toolTip, double.NaN)
        {
            Margin = new Thickness(5, 0, 0, 0);
            UpdateBackground();
        }

        protected override Brush IdleBackground => Accent;

        protected override Brush HoverBackground => AccentHover;
    }
}

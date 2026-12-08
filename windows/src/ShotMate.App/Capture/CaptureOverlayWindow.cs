using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using ShotMate.Core;
using ShotMate.Core.Annotations;
using ShotMate.Marks;
using ShotMate.Native;
using ShotMate.Output;
using ShotMate.Settings;

namespace ShotMate.Capture;

/// <summary>What the user asked to do with the finished screenshot.</summary>
internal enum CaptureOutput
{
    /// <summary>The "After Capture" default from settings (Enter / primary button).</summary>
    Primary,
    Copy,
    SaveAs,
}

/// <summary>
/// Borderless full-screen window covering one monitor during a capture. It starts fully transparent
/// (but still receives the mouse), so it can appear the instant the shortcut fires without showing up
/// in the screenshot being taken underneath it. It shows the frozen image and handles selection,
/// annotation and keyboard input. All coordinates in here are DIPs of this window.
/// </summary>
internal sealed class CaptureOverlayWindow : Window
{
    private enum DragMode { None, Creating, Moving, Resizing, Annotating, MovingAnnotation, ReshapingAnnotation }

    private readonly CaptureCoordinator coordinator;
    private readonly AnnotationToolState toolState;
    private readonly AnnotationDocument document = new();
    private readonly Grid root = new();
    private readonly Image frozenImage = new();
    private readonly AnnotationLayer annotationLayer;
    private readonly SelectionChrome chrome = new();
    private readonly Canvas overlayCanvas = new();
    private readonly PixelPlacement placement;

    private SelectionManager selection = new(RectD.Zero);
    private CaptureToolbar? toolbar;
    private TextBox? textBox;

    private DragMode dragMode;
    private PointD dragAnchor;
    private PointD dragMouse;
    private RectD dragStartRect;
    private SelectionHandle dragHandle;
    private RectD? dragPreviousSelection;
    private int dragAnnotationIndex;
    private int dragAnnotationHandle;
    private Annotation? dragAnnotationStart;

    public CaptureOverlayWindow(MonitorInfo monitor, CaptureCoordinator coordinator, AnnotationToolState toolState)
    {
        Monitor = monitor;
        this.coordinator = coordinator;
        this.toolState = toolState;
        annotationLayer = new AnnotationLayer(document);

        Title = "ShotMate Capture";
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        AllowsTransparency = true;
        ShowInTaskbar = false;
        ShowActivated = false;
        Topmost = true;
        WindowStartupLocation = WindowStartupLocation.Manual;
        UseLayoutRounding = true;
        SnapsToDevicePixels = true;

        // Nearly, but not fully, transparent: pixels with zero alpha would let clicks fall through to the app below.
        Background = new SolidColorBrush(Color.FromArgb(1, 0, 0, 0));

        // Approximate DIP bounds; the exact pixel rectangle is applied by PixelPlacement.
        Left = monitor.X;
        Top = monitor.Y;
        Width = monitor.Width / monitor.Scale;
        Height = monitor.Height / monitor.Scale;
        placement = new PixelPlacement(this, monitor.Bounds);

        // Anything visible now would end up in the screenshot, so the content stays invisible until Reveal.
        root.Background = Brushes.Transparent;
        root.Opacity = 0;
        root.Cursor = Cursors.Cross;
        frozenImage.Stretch = Stretch.Fill;
        root.Children.Add(frozenImage);
        root.Children.Add(annotationLayer);
        root.Children.Add(chrome);
        root.Children.Add(overlayCanvas);
        Content = root;

        root.SizeChanged += (_, _) => OnViewSizeChanged();
        root.LostMouseCapture += (_, _) => EndDrag();
        toolState.ToolChanged += OnToolChanged;

        SourceInitialized += (_, _) =>
        {
            var handle = new WindowInteropHelper(this).Handle;

            // Keeps the overlay out of Alt+Tab.
            NativeMethods.SetExStyle(handle, NativeMethods.GetExStyle(handle) | NativeMethods.WS_EX_TOOLWINDOW);

            // Best effort (Windows 10 2004+): keeps the overlay out of the screen grab entirely.
            NativeMethods.SetWindowDisplayAffinity(handle, NativeMethods.WDA_EXCLUDEFROMCAPTURE);
        };
    }

    public MonitorInfo Monitor { get; }

    public BitmapSource? ScreenImage { get; private set; }

    public bool HasSelection => selection.Rect is not null;

    public bool HasAnnotations => document.HasAnnotations;

    public void Reveal(BitmapSource image)
    {
        ScreenImage = image;
        frozenImage.Source = image;
        Background = Brushes.Black;
        root.Opacity = 1;
        UpdatePixelScale();
    }

    /// <summary>Takes the foreground and keyboard focus so Esc, Enter and the tool keys work.</summary>
    public void FocusForInput()
    {
        var handle = new WindowInteropHelper(this).Handle;
        ForegroundHelper.Activate(handle);
        Activate();
        Keyboard.Focus(this);
        UpdateCursor();
    }

    /// <summary>Called by the coordinator when the user starts selecting on another monitor.</summary>
    public void ClearSelection()
    {
        CommitTextEditing();
        EndDrag();
        selection.Clear();
        SetToolbarVisible(false);
        RefreshChrome();
    }

    /// <summary>Renders the selection plus annotations at the monitor's native pixel density.</summary>
    public RenderedScreenshot? RenderScreenshot()
    {
        CommitTextEditing();
        if (ScreenImage is null || selection.Rect is not { Width: >= 1, Height: >= 1 } rect) return null;
        return ScreenshotRenderer.Render(ScreenImage, new Size(root.ActualWidth, root.ActualHeight), rect, document.Annotations);
    }

    public void Undo()
    {
        if (textBox is not null)
        {
            CancelTextEditing();
            return;
        }
        document.Undo();
        toolState.CanUndo = document.HasAnnotations;
        annotationLayer.Invalidate();
    }

    protected override void OnClosed(EventArgs e)
    {
        toolState.ToolChanged -= OnToolChanged;
        toolbar?.Detach();
        base.OnClosed(e);
    }

    protected override void OnDeactivated(EventArgs e)
    {
        base.OnDeactivated(e);
        coordinator.OverlayDeactivated();
    }

    // MARK: Layout

    private void OnViewSizeChanged()
    {
        if (selection.Rect is null)
        {
            selection = new SelectionManager(new RectD(0, 0, root.ActualWidth, root.ActualHeight));
        }
        UpdatePixelScale();
    }

    private void UpdatePixelScale()
    {
        if (ScreenImage is not null && root.ActualWidth > 0 && root.ActualHeight > 0)
        {
            chrome.SetPixelScale(ScreenImage.PixelWidth / root.ActualWidth, ScreenImage.PixelHeight / root.ActualHeight);
        }
        else
        {
            var dpi = VisualTreeHelper.GetDpi(this);
            chrome.SetPixelScale(dpi.DpiScaleX, dpi.DpiScaleY);
        }
    }

    // MARK: Mouse

    protected override void OnPreviewMouseLeftButtonDown(MouseButtonEventArgs e)
    {
        base.OnPreviewMouseLeftButtonDown(e);

        // Clicking away from the text being typed commits it and is otherwise ignored.
        if (textBox is not null && !textBox.IsMouseOver && toolbar?.IsMouseOver != true)
        {
            CommitTextEditing();
            e.Handled = true;
        }
    }

    protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
    {
        base.OnMouseLeftButtonDown(e);
        // A click inside the text editor belongs to the editor.
        if (textBox is not null) return;
        if (!IsActive) Activate();
        Keyboard.Focus(this);

        var point = ToPoint(e.GetPosition(root));

        if (selection.Rect is { } rect)
        {
            if (document.SelectedIndex is { } selected && document.HandleAt(point) is { } annotationHandle)
            {
                dragMode = DragMode.ReshapingAnnotation;
                dragAnnotationIndex = selected;
                dragAnnotationHandle = annotationHandle;
                dragAnnotationStart = document.Annotations[selected];
                BeginDrag();
                return;
            }

            if (document.SelectedIndex is { } selectedForMove && document.IsOnMoveHandle(point))
            {
                BeginMovingAnnotation(selectedForMove, point);
                return;
            }

            if (selection.HandleAt(point) is { } handle)
            {
                dragMode = DragMode.Resizing;
                dragHandle = handle;
                dragStartRect = rect;
                dragMouse = point;
                BeginDrag();
                return;
            }

            if (toolState.Tool is null && rect.Contains(point) && document.HitAnnotation(point) is { } hit)
            {
                document.Select(hit);
                annotationLayer.Invalidate();
                BeginMovingAnnotation(hit, point);
                return;
            }

            // Ctrl-drag moves the selection even while an annotation tool is active.
            if (toolState.Tool is not null && Keyboard.Modifiers.HasFlag(ModifierKeys.Control) && rect.Contains(point))
            {
                dragMode = DragMode.Moving;
                dragStartRect = rect;
                dragMouse = point;
                BeginDrag();
                root.Cursor = Cursors.SizeAll;
                return;
            }

            if (toolState.Tool is { } tool && rect.Contains(point))
            {
                if (tool == AnnotationTool.Text)
                {
                    BeginTextEditing(point);
                }
                else
                {
                    document.Begin(tool, point, toolState.Style);
                    dragMode = DragMode.Annotating;
                    BeginDrag();
                }
                return;
            }

            if (toolState.Tool is null && rect.Contains(point))
            {
                document.Select(null);
                annotationLayer.Invalidate();
                if (e.ClickCount == 2)
                {
                    coordinator.Finish(CaptureOutput.Primary, this);
                    return;
                }
                dragMode = DragMode.Moving;
                dragStartRect = rect;
                dragMouse = point;
                BeginDrag();
                root.Cursor = Cursors.SizeAll;
                return;
            }
        }

        if (!coordinator.OverlayWillBeginSelection(this)) return;
        // Marks already made are kept; a stray click outside restores the previous selection.
        dragPreviousSelection = document.HasAnnotations ? selection.Rect : null;
        selection.Clear();
        dragMode = DragMode.Creating;
        dragAnchor = point;
        BeginDrag();
        RefreshChrome();
    }

    private void BeginMovingAnnotation(int index, PointD point)
    {
        dragMode = DragMode.MovingAnnotation;
        dragAnnotationIndex = index;
        dragAnnotationStart = document.Annotations[index];
        dragMouse = point;
        BeginDrag();
        root.Cursor = Cursors.SizeAll;
    }

    private void BeginDrag()
    {
        if (dragMode is DragMode.Creating or DragMode.Moving or DragMode.Resizing) SetToolbarVisible(false);
        root.CaptureMouse();
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        base.OnMouseMove(e);
        var point = ToPoint(e.GetPosition(root));

        switch (dragMode)
        {
            case DragMode.Creating:
                selection.Set(selection.RectFrom(dragAnchor, Clamp(point)));
                break;
            case DragMode.Moving:
                selection.Set(selection.Moved(dragStartRect, point.X - dragMouse.X, point.Y - dragMouse.Y));
                break;
            case DragMode.Resizing:
                selection.Set(selection.Resized(dragStartRect, dragHandle, point.X - dragMouse.X, point.Y - dragMouse.Y));
                break;
            case DragMode.Annotating:
                document.Update(point);
                annotationLayer.Invalidate();
                return;
            case DragMode.MovingAnnotation when dragAnnotationStart is { } start:
                document.Replace(dragAnnotationIndex, start.Translated(new SizeD(point.X - dragMouse.X, point.Y - dragMouse.Y)));
                annotationLayer.Invalidate();
                return;
            case DragMode.ReshapingAnnotation when dragAnnotationStart is { } start:
                document.Replace(dragAnnotationIndex, start.MovingHandle(dragAnnotationHandle, point));
                annotationLayer.Invalidate();
                return;
            default:
                UpdateCursor(point);
                return;
        }
        RefreshChrome();
    }

    protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e)
    {
        base.OnMouseLeftButtonUp(e);
        EndDrag();
    }

    private void EndDrag()
    {
        var mode = dragMode;
        if (mode == DragMode.None) return;
        dragMode = DragMode.None;
        dragAnnotationStart = null;
        if (root.IsMouseCaptured) root.ReleaseMouseCapture();

        switch (mode)
        {
            case DragMode.Creating:
                // A click without a drag selects the whole monitor, unless that would discard a selection with marks.
                selection.FinishCreating(dragPreviousSelection);
                dragPreviousSelection = null;
                break;
            case DragMode.Annotating:
                document.End();
                toolState.CanUndo = document.HasAnnotations;
                annotationLayer.Invalidate();
                break;
        }

        RefreshChrome();
        LayoutToolbar();
        UpdateCursor();
    }

    protected override void OnPreviewMouseRightButtonDown(MouseButtonEventArgs e)
    {
        base.OnPreviewMouseRightButtonDown(e);
        e.Handled = true;
        coordinator.Cancel();
    }

    // MARK: Keyboard

    protected override void OnPreviewKeyDown(KeyEventArgs e)
    {
        base.OnPreviewKeyDown(e);
        // While typing a text annotation, the text box owns the keyboard.
        if (textBox is not null || e.Handled) return;

        var key = e.Key == Key.System ? e.SystemKey : e.Key;
        var modifiers = Keyboard.Modifiers;

        if (key == Key.F4 && modifiers == ModifierKeys.Alt)
        {
            e.Handled = true;
            coordinator.Cancel();
            return;
        }

        if (modifiers == ModifierKeys.Control)
        {
            switch (key)
            {
                case Key.Z: Undo(); break;
                case Key.C when HasSelection: coordinator.Finish(CaptureOutput.Copy, this); break;
                case Key.S when HasSelection: coordinator.Finish(CaptureOutput.SaveAs, this); break;
                case Key.W: coordinator.Cancel(); break;
                default: return;
            }
            e.Handled = true;
            return;
        }

        switch (key)
        {
            case Key.Escape:
                coordinator.Cancel();
                break;
            case Key.Return:
                if (HasSelection) coordinator.Finish(CaptureOutput.Primary, this);
                break;
            case Key.Delete or Key.Back:
                document.DeleteSelected();
                toolState.CanUndo = document.HasAnnotations;
                annotationLayer.Invalidate();
                break;
            case Key.Left or Key.Right or Key.Up or Key.Down:
                NudgeSelection(key, modifiers.HasFlag(ModifierKeys.Shift) ? 10 : 1);
                break;
            default:
                if (modifiers != ModifierKeys.None || !HasSelection || ToolForKey(key) is not { } tool) return;
                toolState.Tool = toolState.Tool == tool ? null : tool;
                break;
        }
        e.Handled = true;
    }

    private static AnnotationTool? ToolForKey(Key key) =>
        key is >= Key.A and <= Key.Z ? AnnotationTools.FromKey((char)('A' + (key - Key.A))) : null;

    private void NudgeSelection(Key key, double step)
    {
        if (selection.Rect is not { } rect) return;
        var (dx, dy) = key switch
        {
            Key.Left => (-step, 0.0),
            Key.Right => (step, 0.0),
            Key.Up => (0.0, -step),
            _ => (0.0, step),
        };
        selection.Set(selection.Moved(rect, dx, dy));
        RefreshChrome();
        LayoutToolbar();
    }

    // MARK: Selection state

    private void RefreshChrome()
    {
        chrome.Selection = selection.Rect;
        chrome.ShowsHandles = dragMode != DragMode.Creating && selection.Rect is not null;
        annotationLayer.ClipRect = selection.Rect;
    }

    private void OnToolChanged()
    {
        CommitTextEditing();
        UpdateCursor();
    }

    // MARK: Toolbar

    private CaptureToolbar CreateToolbar()
    {
        var bar = new CaptureToolbar(
            toolState,
            Preferences.Current.AfterCapture,
            onUndo: Undo,
            onCancel: coordinator.Cancel,
            onSave: () => coordinator.Finish(CaptureOutput.SaveAs, this),
            onPrimary: () => coordinator.Finish(CaptureOutput.Primary, this));
        overlayCanvas.Children.Add(bar);
        return bar;
    }

    private void SetToolbarVisible(bool visible)
    {
        if (visible) LayoutToolbar();
        else if (toolbar is not null) toolbar.Visibility = Visibility.Collapsed;
    }

    private void LayoutToolbar()
    {
        if (selection.Rect is not { } rect)
        {
            SetToolbarVisible(false);
            return;
        }

        var bar = toolbar ??= CreateToolbar();
        bar.Visibility = Visibility.Visible;
        bar.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        var origin = ToolbarPlacement.Compute(rect, new SizeD(bar.DesiredSize.Width, bar.DesiredSize.Height), selection.Bounds);
        Canvas.SetLeft(bar, origin.X);
        Canvas.SetTop(bar, origin.Y);
    }

    // MARK: Text annotations

    private void BeginTextEditing(PointD point)
    {
        var style = toolState.Style;
        var brush = AnnotationDrawing.ToBrush(style.Color);
        var box = new TextBox
        {
            FontFamily = AnnotationDrawing.TextFontFamily,
            FontWeight = AnnotationDrawing.TextFontWeight,
            FontSize = style.FontSize,
            Foreground = brush,
            CaretBrush = brush,
            Background = new SolidColorBrush(Color.FromArgb(0x14, 0, 0, 0)),
            BorderBrush = new SolidColorBrush(Color.FromArgb(0xB3, 255, 255, 255)),
            BorderThickness = new Thickness(1),
            Padding = new Thickness(2, 0, 2, 0),
            MinWidth = 40,
            MaxWidth = Math.Max(40, selection.Bounds.MaxX - point.X + 4),
            AcceptsReturn = false,
            AcceptsTab = false,
            ContextMenu = null,
            Tag = style,
        };
        box.PreviewKeyDown += OnTextBoxKeyDown;
        box.LostKeyboardFocus += (_, _) => CommitTextEditing();

        overlayCanvas.Children.Add(box);
        box.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        Canvas.SetLeft(box, point.X - 4);
        Canvas.SetTop(box, point.Y - box.DesiredSize.Height / 2);
        textBox = box;
        UpdateCursor();

        // Focus once layout has run; a not-yet-visible element can't take keyboard focus.
        Dispatcher.BeginInvoke(DispatcherPriority.Input, () =>
        {
            if (textBox != box) return;
            box.Focus();
            Keyboard.Focus(box);
        });
    }

    private void OnTextBoxKeyDown(object sender, KeyEventArgs e)
    {
        if (e.Key is Key.Return or Key.Escape)
        {
            e.Handled = true;
            CommitTextEditing();
        }
    }

    private void CommitTextEditing()
    {
        if (textBox is not { } box) return;
        textBox = null;

        var style = (AnnotationStyle)box.Tag;
        var text = box.Text;
        var origin = TextOrigin(box);
        overlayCanvas.Children.Remove(box);
        Keyboard.Focus(this);

        var size = AnnotationDrawing.MeasureText(text, style, VisualTreeHelper.GetDpi(this).PixelsPerDip);
        document.Add(new TextAnnotation(text, origin, style, size));
        toolState.CanUndo = document.HasAnnotations;
        annotationLayer.Invalidate();
    }

    private void CancelTextEditing()
    {
        if (textBox is not { } box) return;
        textBox = null;
        overlayCanvas.Children.Remove(box);
        Keyboard.Focus(this);
    }

    /// <summary>Where the editor draws its first character, so the committed annotation lands exactly where the typed text was.</summary>
    private PointD TextOrigin(TextBox box)
    {
        box.UpdateLayout();
        var character = box.GetRectFromCharacterIndex(0);
        if (!character.IsEmpty)
        {
            var origin = box.TranslatePoint(character.TopLeft, root);
            return new PointD(origin.X, origin.Y);
        }
        return new PointD(Canvas.GetLeft(box) + 3, Canvas.GetTop(box) + 1);
    }

    // MARK: Cursor

    private void UpdateCursor() => UpdateCursor(ToPoint(Mouse.GetPosition(root)));

    private void UpdateCursor(PointD point) => root.Cursor = CursorAt(point);

    private Cursor CursorAt(PointD point)
    {
        if (toolbar is { IsVisible: true, IsMouseOver: true }) return Cursors.Arrow;
        if (textBox is not null && textBox.IsMouseOver) return Cursors.IBeam;
        if (selection.Rect is not { } rect) return Cursors.Cross;
        if (document.HandleAt(point) is not null) return Cursors.Cross;
        if (document.IsOnMoveHandle(point)) return Cursors.Hand;
        if (selection.HandleAt(point) is { } handle) return ResizeCursor(handle);
        if (rect.Contains(point))
        {
            if (toolState.Tool is null && document.HitAnnotation(point) is not null) return Cursors.Hand;
            return toolState.Tool switch
            {
                AnnotationTool.Text => Cursors.IBeam,
                not null => Cursors.Cross,
                null => Cursors.Hand,
            };
        }
        return document.HasAnnotations ? Cursors.Arrow : Cursors.Cross;
    }

    private static Cursor ResizeCursor(SelectionHandle handle) => handle switch
    {
        SelectionHandle.TopLeft or SelectionHandle.BottomRight => Cursors.SizeNWSE,
        SelectionHandle.TopRight or SelectionHandle.BottomLeft => Cursors.SizeNESW,
        SelectionHandle.Top or SelectionHandle.Bottom => Cursors.SizeNS,
        _ => Cursors.SizeWE,
    };

    // MARK: Helpers

    private static PointD ToPoint(Point point) => new(point.X, point.Y);

    private PointD Clamp(PointD point) => new(
        Math.Min(Math.Max(point.X, selection.Bounds.MinX), selection.Bounds.MaxX),
        Math.Min(Math.Max(point.Y, selection.Bounds.MinY), selection.Bounds.MaxY));
}

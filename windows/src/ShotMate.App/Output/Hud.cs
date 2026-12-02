using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Effects;
using System.Windows.Shapes;
using System.Windows.Threading;
using ShotMate.Native;

namespace ShotMate.Output;

/// <summary>A brief confirmation bubble ("Copied to Clipboard") that never takes focus or clicks.</summary>
internal sealed class Hud : Window
{
    private const double ShadowMargin = 14;
    private static Hud? current;
    private readonly DispatcherTimer timer = new() { Interval = TimeSpan.FromMilliseconds(1100) };
    private readonly Border bubble;
    private readonly MonitorInfo monitor;
    private PixelPlacement? placement;
    private bool isClosed;

    private Hud(string message, MonitorInfo monitor)
    {
        this.monitor = monitor;

        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        AllowsTransparency = true;
        Background = Brushes.Transparent;
        ShowInTaskbar = false;
        ShowActivated = false;
        Topmost = true;
        Focusable = false;
        IsHitTestVisible = false;
        WindowStartupLocation = WindowStartupLocation.Manual;

        var check = new Path
        {
            Data = Geometry.Parse("M4 12.5 L9.5 18 L20 6.5"),
            Stroke = new SolidColorBrush(Color.FromRgb(0x34, 0xC7, 0x59)),
            StrokeThickness = 2.4,
            StrokeStartLineCap = PenLineCap.Round,
            StrokeEndLineCap = PenLineCap.Round,
            StrokeLineJoin = PenLineJoin.Round,
        };
        var icon = new Viewbox { Width = 16, Height = 16, Child = new Canvas { Width = 24, Height = 24, Children = { check } } };

        bubble = new Border
        {
            Margin = new Thickness(ShadowMargin),
            Padding = new Thickness(16, 9, 18, 9),
            CornerRadius = new CornerRadius(20),
            Background = new SolidColorBrush(Color.FromArgb(0xEE, 0x28, 0x28, 0x2A)),
            BorderBrush = new SolidColorBrush(Color.FromArgb(0x30, 255, 255, 255)),
            BorderThickness = new Thickness(1),
            Effect = new DropShadowEffect { BlurRadius = 14, ShadowDepth = 2, Opacity = 0.35, Color = Colors.Black },
            Child = new StackPanel
            {
                Orientation = Orientation.Horizontal,
                Children =
                {
                    icon,
                    new TextBlock
                    {
                        Text = message,
                        Foreground = Brushes.White,
                        FontSize = 13,
                        FontWeight = FontWeights.Medium,
                        Margin = new Thickness(8, 0, 0, 0),
                        VerticalAlignment = VerticalAlignment.Center,
                    },
                },
            },
        };
        Content = bubble;

        SourceInitialized += (_, _) =>
        {
            // Click-through, never activates, and stays out of Alt+Tab.
            var handle = new System.Windows.Interop.WindowInteropHelper(this).Handle;
            NativeMethods.SetExStyle(handle, NativeMethods.GetExStyle(handle)
                | NativeMethods.WS_EX_NOACTIVATE | NativeMethods.WS_EX_TOOLWINDOW | NativeMethods.WS_EX_TRANSPARENT);
        };
        timer.Tick += (_, _) =>
        {
            timer.Stop();
            FadeOut();
        };
    }

    public static void Notify(string message)
    {
        Dismiss();

        var monitors = MonitorInfo.GetAll();
        var target = MonitorInfo.FromCursor(monitors);
        if (target is null) return;

        var hud = new Hud(message, target);
        current = hud;
        hud.Present();
    }

    public static void Dismiss()
    {
        if (current is not { } hud) return;
        current = null;
        hud.timer.Stop();
        hud.Close();
    }

    protected override void OnClosed(EventArgs e)
    {
        isClosed = true;
        base.OnClosed(e);
    }

    private void Present()
    {
        // Measure first so the bottom-centre position can be computed in the target monitor's pixels.
        Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        var scale = monitor.Scale;
        var widthPx = (int)Math.Ceiling(DesiredSize.Width * scale) + 2;
        var heightPx = (int)Math.Ceiling(DesiredSize.Height * scale) + 2;
        var work = monitor.Work;
        var x = work.X + (work.Width - widthPx) / 2;
        var y = work.Y + work.Height - heightPx - (int)Math.Round(60 * scale);

        placement = new PixelPlacement(this, new Int32Rect(x, y, widthPx, heightPx));
        Show();
        timer.Start();
    }

    private void FadeOut()
    {
        var animation = new DoubleAnimation(0, TimeSpan.FromMilliseconds(250));
        animation.Completed += (_, _) =>
        {
            if (current == this) current = null;
            if (!isClosed) Close();
        };
        BeginAnimation(OpacityProperty, animation);
    }
}

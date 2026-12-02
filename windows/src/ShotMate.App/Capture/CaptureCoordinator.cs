using System.IO;
using System.Windows;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Microsoft.Win32;
using ShotMate.Core;
using ShotMate.Marks;
using ShotMate.Native;
using ShotMate.Output;
using ShotMate.Settings;

namespace ShotMate.Capture;

/// <summary>
/// Runs one capture session from hotkey to clipboard. Each monitor gets its own overlay, and the
/// selection is confined to the monitor the drag starts on.
/// </summary>
internal sealed class CaptureCoordinator
{
    /// <summary>Longest a capture may take before it is abandoned, so a stalled grab can't leave invisible overlays up and the hotkey dead.</summary>
    private static readonly TimeSpan CaptureTimeout = TimeSpan.FromSeconds(3);

    private readonly List<CaptureOverlayWindow> overlays = [];
    private IntPtr previousWindow;

    /// <summary>Identifies the in-flight capture so a late result from an abandoned one is dropped.</summary>
    private int generation;

    private bool isRevealed;
    private bool isSaving;

    private CaptureCoordinator()
    {
    }

    public static CaptureCoordinator Shared { get; } = new();

    public bool IsCapturing { get; private set; }

    public void Start()
    {
        if (IsCapturing) return;

        var monitors = MonitorInfo.GetAll();
        if (monitors.Count == 0)
        {
            Alerts.Show("ShotMate", "ShotMate couldn't find a display to capture.");
            return;
        }

        IsCapturing = true;
        isRevealed = false;
        isSaving = false;
        Hud.Dismiss();
        previousWindow = ForegroundHelper.CurrentForeignWindow();
        var current = ++generation;

        // The grab starts before any window work and off the UI thread: building and showing
        // full-screen overlays takes long enough to delay it noticeably otherwise.
        var capture = Task.Run(() => monitors.Select(ScreenCapturer.Capture).ToArray());

        // The overlays go up while the grab runs. They stay transparent until it finishes, and
        // aren't activated, so the app underneath still looks active in the screenshot.
        try
        {
            ShowOverlays(monitors);
        }
        catch (Exception ex)
        {
            Close(restoreFocus: false);
            Alerts.Show(ex);
            return;
        }

        _ = RevealWhenReadyAsync(current, capture);
    }

    public void Cancel() => Close(restoreFocus: true);

    /// <summary>Returns false when another monitor already holds annotations, so a stray drag there can't discard the user's work.</summary>
    public bool OverlayWillBeginSelection(CaptureOverlayWindow overlay)
    {
        var others = overlays.Where(o => o != overlay).ToList();
        if (others.Any(o => o.HasAnnotations)) return false;
        foreach (var other in others.Where(o => o.HasSelection)) other.ClearSelection();
        return true;
    }

    /// <summary>
    /// If every overlay lost the foreground (Alt+Tab, a click on another window), end the capture
    /// rather than leave a full-screen overlay that can't be dismissed from the keyboard.
    /// </summary>
    public void OverlayDeactivated()
    {
        if (!IsCapturing || !isRevealed || isSaving) return;

        var current = generation;
        Application.Current.Dispatcher.BeginInvoke(DispatcherPriority.Background, () =>
        {
            if (!IsCapturing || current != generation || isSaving) return;
            if (overlays.Any(o => o.IsActive)) return;
            if (ForegroundHelper.BelongsToThisProcess(NativeMethods.GetForegroundWindow())) return;
            Close(restoreFocus: false);
        });
    }

    public void Finish(CaptureOutput output, CaptureOverlayWindow overlay)
    {
        if (!IsCapturing || isSaving) return;
        if (overlay.RenderScreenshot() is not { } screenshot) return;

        if (output == CaptureOutput.SaveAs)
        {
            SaveWithDialog(screenshot, overlay);
            return;
        }

        var action = output switch
        {
            CaptureOutput.Primary => Preferences.Current.AfterCapture,
            _ => AfterCaptureAction.Copy,
        };

        string message;
        try
        {
            switch (action)
            {
                case AfterCaptureAction.Copy:
                    ClipboardService.Copy(screenshot);
                    message = "Copied to Clipboard";
                    break;
                case AfterCaptureAction.Save:
                    message = "Saved to " + FolderName(ImageSaver.SaveToDefaultLocation(screenshot));
                    break;
                default:
                    ClipboardService.Copy(screenshot);
                    ImageSaver.SaveToDefaultLocation(screenshot);
                    message = "Copied and Saved";
                    break;
            }
        }
        catch (Exception ex)
        {
            Close(restoreFocus: true);
            Alerts.Show(ex);
            return;
        }

        Close(restoreFocus: true);
        Hud.Notify(message);
    }

    private static string FolderName(string path) =>
        Path.GetFileName(Path.GetDirectoryName(path)) is { Length: > 0 } name ? name : path;

    private async Task RevealWhenReadyAsync(int current, Task<BitmapSource[]> capture)
    {
        var finished = await Task.WhenAny(capture, Task.Delay(CaptureTimeout));
        if (current != generation || !IsCapturing) return;

        if (finished != capture)
        {
            generation++;
            Close(restoreFocus: false);
            return;
        }

        try
        {
            Reveal(await capture);
        }
        catch (Exception ex)
        {
            Close(restoreFocus: false);
            Alerts.Show(ex);
        }
    }

    private void ShowOverlays(IReadOnlyList<MonitorInfo> monitors)
    {
        var toolState = new AnnotationToolState();
        foreach (var monitor in monitors)
        {
            overlays.Add(new CaptureOverlayWindow(monitor, this, toolState));
        }
        foreach (var overlay in overlays) overlay.Show();

        // Plugging or unplugging a monitor mid-capture would leave the overlays misaligned.
        SystemEvents.DisplaySettingsChanged += OnDisplaySettingsChanged;
    }

    private void Reveal(BitmapSource[] images)
    {
        for (var index = 0; index < overlays.Count && index < images.Length; index++)
        {
            overlays[index].Reveal(images[index]);
        }
        isRevealed = true;

        var key = OverlayUnderCursor() ?? overlays[0];
        key.FocusForInput();

        // If Windows refused the foreground switch, try once more shortly after.
        var current = generation;
        var retry = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(200) };
        retry.Tick += (_, _) =>
        {
            retry.Stop();
            if (IsCapturing && current == generation && !overlays.Any(o => o.IsActive)) key.FocusForInput();
        };
        retry.Start();
    }

    private CaptureOverlayWindow? OverlayUnderCursor()
    {
        if (!NativeMethods.GetCursorPos(out var point)) return null;
        return overlays.FirstOrDefault(o =>
            point.X >= o.Monitor.X && point.X < o.Monitor.X + o.Monitor.Width &&
            point.Y >= o.Monitor.Y && point.Y < o.Monitor.Y + o.Monitor.Height);
    }

    private void SaveWithDialog(RenderedScreenshot screenshot, CaptureOverlayWindow owner)
    {
        // The dialog is owned by the (topmost) overlay so it appears above the frozen screen.
        isSaving = true;
        foreach (var overlay in overlays) overlay.IsEnabled = false;

        ImageSaver.PanelResult result;
        try
        {
            result = ImageSaver.SaveWithDialog(screenshot, owner);
        }
        catch (Exception ex)
        {
            Close(restoreFocus: true);
            Alerts.Show(ex);
            return;
        }

        if (!IsCapturing) return;
        isSaving = false;
        foreach (var overlay in overlays) overlay.IsEnabled = true;

        if (result is ImageSaver.PanelResult.Saved)
        {
            Close(restoreFocus: true);
            Hud.Notify("Saved");
        }
        else
        {
            // Back to the capture, annotations intact.
            owner.FocusForInput();
        }
    }

    private void OnDisplaySettingsChanged(object? sender, EventArgs e)
    {
        // Raised on a background thread.
        Application.Current?.Dispatcher.BeginInvoke(() =>
        {
            if (IsCapturing && !isSaving) Cancel();
        });
    }

    private void Close(bool restoreFocus)
    {
        if (!IsCapturing) return;
        SystemEvents.DisplaySettingsChanged -= OnDisplaySettingsChanged;

        IsCapturing = false;
        isRevealed = false;
        isSaving = false;
        var windows = overlays.ToArray();
        overlays.Clear();
        foreach (var window in windows) window.Close();

        // Hand focus straight back to the app the user was in, ready for Ctrl+V.
        if (restoreFocus && previousWindow != IntPtr.Zero && NativeMethods.IsWindow(previousWindow))
        {
            ForegroundHelper.Activate(previousWindow);
        }
        previousWindow = IntPtr.Zero;
    }
}

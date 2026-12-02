using System.Windows;
using System.Windows.Interop;
using System.Windows.Threading;
using ShotMate.Capture;
using ShotMate.Core;
using ShotMate.Hotkey;
using ShotMate.Native;
using ShotMate.Output;
using ShotMate.Settings;
using ShotMate.Shell;

namespace ShotMate;

/// <summary>Tray-only app: no main window, just the notification icon, the global shortcut and the capture overlay.</summary>
public partial class App : Application
{
    private Mutex? singleInstance;
    private MessageWindow? messageWindow;
    private HotkeyService? hotkeys;
    private ShortcutRecorder? recorder;
    private TrayIcon? tray;
    private SettingsWindow? settingsWindow;

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);

        singleInstance = new Mutex(initiallyOwned: true, @"Local\ShotMate.SingleInstance", out var isFirstInstance);
        if (!isFirstInstance)
        {
            singleInstance.Dispose();
            singleInstance = null;
            Shutdown();
            return;
        }

        DispatcherUnhandledException += (_, args) =>
        {
            args.Handled = true;
            Alerts.Show(args.Exception);
        };

        Preferences.Load();
        ConfigureLaunchAtLogin();

        messageWindow = new MessageWindow();
        hotkeys = new HotkeyService(messageWindow);
        hotkeys.Pressed += () => Dispatcher.InvokeAsync(StartCapture, DispatcherPriority.Send);

        recorder = new ShortcutRecorder(hotkeys);
        recorder.ShortcutChanged += UpdateTrayShortcut;

        tray = new TrayIcon(messageWindow);
        tray.CaptureRequested += () => _ = StartCaptureAfterMenuClosesAsync();
        tray.SettingsRequested += ShowSettings;
        tray.QuitRequested += Shutdown;
        tray.Show();

        recorder.RestoreCurrentShortcut();
        UpdateTrayShortcut();

        if (!hotkeys.IsRegistered)
        {
            // The settings window shows the recorder's "already in use" message.
            ShowSettings();
        }
        else if (Preferences.IsFirstRun)
        {
            tray.ShowBalloon("ShotMate is running", $"Press {Preferences.Current.Shortcut.DisplayString} to take a screenshot.");
        }
        Preferences.Save();
    }

    protected override void OnExit(ExitEventArgs e)
    {
        recorder?.Cancel();
        hotkeys?.Unregister();
        tray?.Dispose();
        messageWindow?.Dispose();
        if (singleInstance is not null)
        {
            singleInstance.ReleaseMutex();
            singleInstance.Dispose();
        }
        base.OnExit(e);
    }

    private static void ConfigureLaunchAtLogin()
    {
        var settings = Preferences.Current;
        if (!settings.LaunchAtLoginInitialized)
        {
            // On by default, like the macOS app; only the first run does this so an opt-out sticks.
            LaunchAtLogin.SetEnabled(true);
            settings.LaunchAtLoginInitialized = true;
            Preferences.Save();
        }
        else
        {
            LaunchAtLogin.RefreshPath();
        }
    }

    private void UpdateTrayShortcut()
    {
        if (tray is not null && hotkeys is not null)
        {
            tray.ShortcutText = hotkeys.IsRegistered ? Preferences.Current.Shortcut.DisplayString : "";
        }
    }

    private void StartCapture()
    {
        if (recorder is { IsRecording: true }) return;
        CaptureCoordinator.Shared.Start();
    }

    /// <summary>Gives the tray menu a moment to disappear so it can't show up in the screenshot.</summary>
    private async Task StartCaptureAfterMenuClosesAsync()
    {
        await Task.Delay(200);
        StartCapture();
    }

    private void ShowSettings()
    {
        if (recorder is null) return;

        if (settingsWindow is null)
        {
            settingsWindow = new SettingsWindow(recorder);
            settingsWindow.Closed += (_, _) => settingsWindow = null;
            settingsWindow.Show();
        }
        else if (settingsWindow.WindowState == WindowState.Minimized)
        {
            settingsWindow.WindowState = WindowState.Normal;
        }
        ForegroundHelper.Activate(new WindowInteropHelper(settingsWindow).Handle);
    }
}

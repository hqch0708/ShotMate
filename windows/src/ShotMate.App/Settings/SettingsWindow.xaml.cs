using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using ShotMate.Core;
using ShotMate.Hotkey;
using ShotMate.Shell;

namespace ShotMate.Settings;

/// <summary>The three settings ShotMate has: shortcut, after-capture action, launch at login.</summary>
public partial class SettingsWindow : Window
{
    private readonly ShortcutRecorder recorder;
    private bool isLoading = true;

    internal SettingsWindow(ShortcutRecorder recorder)
    {
        this.recorder = recorder;
        InitializeComponent();

        foreach (var action in Enum.GetValues<AfterCaptureAction>())
        {
            AfterCaptureBox.Items.Add(new ComboBoxItem { Content = action.Title(), Tag = action });
        }
        AfterCaptureBox.SelectedIndex = (int)Preferences.Current.AfterCapture;
        LaunchBox.IsChecked = LaunchAtLogin.IsEnabled;
        isLoading = false;

        recorder.Changed += UpdateShortcutUi;
        UpdateShortcutUi();
    }

    protected override void OnClosed(EventArgs e)
    {
        recorder.Changed -= UpdateShortcutUi;
        // Leaving while recording must not leave the global shortcut unregistered.
        recorder.Cancel();
        base.OnClosed(e);
    }

    protected override void OnDeactivated(EventArgs e)
    {
        base.OnDeactivated(e);
        recorder.Cancel();
    }

    // MARK: Shortcut recorder

    protected override void OnPreviewKeyDown(KeyEventArgs e)
    {
        base.OnPreviewKeyDown(e);
        if (!recorder.IsRecording) return;

        e.Handled = true;
        if (e.IsRepeat) return;
        recorder.HandleKeyDown(VirtualKeyOf(e), CurrentModifiers());
    }

    protected override void OnPreviewKeyUp(KeyEventArgs e)
    {
        base.OnPreviewKeyUp(e);
        if (!recorder.IsRecording) return;

        e.Handled = true;
        var key = ResolveKey(e);
        if (key == Key.Snapshot)
        {
            // Windows only reports Print Screen as a key release.
            recorder.HandleKeyDown(VirtualKeyOf(e), CurrentModifiers());
            return;
        }
        recorder.HandleModifiersChanged(CurrentModifiers());
    }

    private static Key ResolveKey(KeyEventArgs e) => e.Key switch
    {
        Key.System => e.SystemKey,
        Key.ImeProcessed => e.ImeProcessedKey,
        Key.DeadCharProcessed => e.DeadCharProcessedKey,
        _ => e.Key,
    };

    private static uint VirtualKeyOf(KeyEventArgs e) => (uint)KeyInterop.VirtualKeyFromKey(ResolveKey(e));

    private static KeyModifiers CurrentModifiers()
    {
        var wpf = Keyboard.Modifiers;
        var result = KeyModifiers.None;
        if (wpf.HasFlag(ModifierKeys.Control)) result |= KeyModifiers.Control;
        if (wpf.HasFlag(ModifierKeys.Alt)) result |= KeyModifiers.Alt;
        if (wpf.HasFlag(ModifierKeys.Shift)) result |= KeyModifiers.Shift;
        if (wpf.HasFlag(ModifierKeys.Windows)) result |= KeyModifiers.Win;
        return result;
    }

    private void OnChangeClicked(object sender, RoutedEventArgs e)
    {
        if (recorder.IsRecording) recorder.Cancel();
        else recorder.Start();
    }

    private void OnResetClicked(object sender, RoutedEventArgs e) => recorder.ResetToDefault();

    private void UpdateShortcutUi()
    {
        KeyCapsPanel.Children.Clear();
        if (recorder.IsRecording)
        {
            if (recorder.LiveModifiers == KeyModifiers.None)
            {
                PromptText.Visibility = Visibility.Visible;
            }
            else
            {
                PromptText.Visibility = Visibility.Collapsed;
                foreach (var name in KeyCombo.ModifierNames(recorder.LiveModifiers)) KeyCapsPanel.Children.Add(KeyCap(name, highlighted: true));
            }
        }
        else
        {
            PromptText.Visibility = Visibility.Collapsed;
            foreach (var name in recorder.Shortcut.KeyCaps) KeyCapsPanel.Children.Add(KeyCap(name, highlighted: false));
        }

        ChangeButton.Content = recorder.IsRecording ? "Cancel" : "Change Shortcut";
        ResetButton.Visibility = recorder.Shortcut != KeyCombo.Default && !recorder.IsRecording ? Visibility.Visible : Visibility.Collapsed;
        HintText.Visibility = recorder.IsRecording ? Visibility.Visible : Visibility.Collapsed;

        if (recorder.CurrentMessage is { } message)
        {
            var isError = message.Kind == ShortcutRecorder.MessageKind.Error;
            MessageText.Text = (isError ? "✖  " : "⚠  ") + message.Text;
            MessageText.Foreground = new SolidColorBrush(isError ? Color.FromRgb(0xC4, 0x2B, 0x1C) : Color.FromRgb(0x9D, 0x5D, 0x00));
            MessageText.Visibility = Visibility.Visible;
        }
        else
        {
            MessageText.Visibility = Visibility.Collapsed;
        }
    }

    private static Border KeyCap(string text, bool highlighted) => new()
    {
        MinWidth = 24,
        MinHeight = 24,
        Margin = new Thickness(0, 0, 4, 0),
        Padding = new Thickness(7, 2, 7, 2),
        CornerRadius = new CornerRadius(5),
        BorderThickness = new Thickness(1),
        BorderBrush = new SolidColorBrush(Color.FromRgb(0xC8, 0xC8, 0xC8)),
        Background = new SolidColorBrush(highlighted ? Color.FromRgb(0xDC, 0xEB, 0xFA) : Color.FromRgb(0xF1, 0xF1, 0xF1)),
        Child = new TextBlock
        {
            Text = text,
            FontWeight = FontWeights.Medium,
            FontSize = 12,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
        },
    };

    // MARK: After Capture and Launch at Login

    private void OnAfterCaptureChanged(object sender, SelectionChangedEventArgs e)
    {
        if (isLoading || AfterCaptureBox.SelectedItem is not ComboBoxItem { Tag: AfterCaptureAction action }) return;
        Preferences.Current.AfterCapture = action;
        Preferences.Save();
    }

    private void OnLaunchClicked(object sender, RoutedEventArgs e)
    {
        var enable = LaunchBox.IsChecked == true;
        if (LaunchAtLogin.SetEnabled(enable))
        {
            LaunchError.Visibility = Visibility.Collapsed;
            return;
        }

        LaunchBox.IsChecked = !enable;
        LaunchError.Text = "Windows didn't let ShotMate change this. Try again, or use Task Manager › Startup apps.";
        LaunchError.Visibility = Visibility.Visible;
    }
}

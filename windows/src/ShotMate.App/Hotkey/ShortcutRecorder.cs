using ShotMate.Core;
using ShotMate.Settings;

namespace ShotMate.Hotkey;

/// <summary>
/// Listens for the next key combination while the user is changing the shortcut.
/// The current global hot key is suspended while recording, so pressing it is recorded
/// instead of starting a capture.
/// </summary>
internal sealed class ShortcutRecorder
{
    public enum MessageKind { Error, Warning }

    public sealed record Message(string Text, MessageKind Kind);

    private readonly HotkeyService hotkeys;

    public ShortcutRecorder(HotkeyService hotkeys)
    {
        this.hotkeys = hotkeys;
    }

    /// <summary>Raised whenever anything the UI shows (state, live modifiers, message) changed.</summary>
    public event Action? Changed;

    /// <summary>Raised after a new shortcut was registered and saved.</summary>
    public event Action? ShortcutChanged;

    public bool IsRecording { get; private set; }

    public KeyModifiers LiveModifiers { get; private set; }

    public Message? CurrentMessage { get; private set; }

    public KeyCombo Shortcut => Preferences.Current.Shortcut;

    public void Start()
    {
        if (IsRecording) return;
        CurrentMessage = null;
        LiveModifiers = KeyModifiers.None;
        IsRecording = true;
        hotkeys.Unregister();
        Changed?.Invoke();
    }

    public void Cancel()
    {
        if (!IsRecording) return;
        Stop();
        RestoreCurrentShortcut();
        Changed?.Invoke();
    }

    public void ResetToDefault()
    {
        Cancel();
        Apply(KeyCombo.Default);
        Changed?.Invoke();
    }

    /// <summary>Registers the saved shortcut. On failure, <see cref="CurrentMessage"/> explains why.</summary>
    public void RestoreCurrentShortcut()
    {
        if (hotkeys.TryRegister(Shortcut)) return;
        CurrentMessage = new Message($"{Shortcut.DisplayString} is in use by another app. Choose a different shortcut.", MessageKind.Error);
        Changed?.Invoke();
    }

    /// <summary>Feeds a key press while recording. <paramref name="virtualKey"/> may be a modifier key.</summary>
    public void HandleKeyDown(uint virtualKey, KeyModifiers modifiers)
    {
        if (!IsRecording) return;

        if (VirtualKeys.IsModifierKey(virtualKey))
        {
            LiveModifiers = modifiers;
            Changed?.Invoke();
            return;
        }
        if (virtualKey == VirtualKeys.Escape && modifiers == KeyModifiers.None)
        {
            Cancel();
            return;
        }
        Apply(new KeyCombo(virtualKey, modifiers));
        Changed?.Invoke();
    }

    public void HandleModifiersChanged(KeyModifiers modifiers)
    {
        if (!IsRecording) return;
        LiveModifiers = modifiers;
        Changed?.Invoke();
    }

    private void Stop()
    {
        IsRecording = false;
        LiveModifiers = KeyModifiers.None;
    }

    private void Apply(KeyCombo combo)
    {
        var validation = ShortcutValidator.Validate(combo);
        if (validation.Kind == ShortcutValidationKind.Invalid)
        {
            CurrentMessage = new Message(validation.Message!, MessageKind.Error);
            return;
        }

        if (!hotkeys.TryRegister(combo))
        {
            CurrentMessage = new Message($"Another app is already using {combo.DisplayString}. Try a different shortcut.", MessageKind.Error);
            if (!IsRecording) RestoreCurrentShortcut();
            return;
        }

        Stop();
        Preferences.Current.Shortcut = combo;
        Preferences.Save();
        CurrentMessage = validation.Kind == ShortcutValidationKind.Warning
            ? new Message(validation.Message!, MessageKind.Warning)
            : null;
        ShortcutChanged?.Invoke();
    }
}

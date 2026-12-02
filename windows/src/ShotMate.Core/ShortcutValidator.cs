namespace ShotMate.Core;

public enum ShortcutValidationKind { Ok, Warning, Invalid }

public readonly record struct ShortcutValidation(ShortcutValidationKind Kind, string? Message = null)
{
    public static readonly ShortcutValidation Ok = new(ShortcutValidationKind.Ok);

    public static ShortcutValidation Warning(string message) => new(ShortcutValidationKind.Warning, message);

    public static ShortcutValidation Invalid(string message) => new(ShortcutValidationKind.Invalid, message);
}

/// <summary>
/// Rejects shortcuts that would break normal typing or standard app commands, and
/// flags ones that collide with Windows's own keyboard shortcuts.
/// </summary>
public static class ShortcutValidator
{
    /// <summary>Plain Ctrl shortcuts that nearly every app relies on.</summary>
    private static readonly HashSet<uint> ReservedControlKeys =
    [
        VirtualKeys.A, VirtualKeys.C, VirtualKeys.F, VirtualKeys.N, VirtualKeys.O, VirtualKeys.P, VirtualKeys.S,
        VirtualKeys.T, VirtualKeys.V, VirtualKeys.W, VirtualKeys.X, VirtualKeys.Y, VirtualKeys.Z,
    ];

    /// <summary>Plain Win shortcuts that Windows keeps for itself and never lets an app register.</summary>
    private static readonly HashSet<uint> ReservedWinKeys =
    [
        VirtualKeys.L, VirtualKeys.D, VirtualKeys.E, VirtualKeys.R, VirtualKeys.M, VirtualKeys.I,
        VirtualKeys.X, VirtualKeys.Tab, VirtualKeys.Space,
    ];

    private const KeyModifiers Ctrl = KeyModifiers.Control;
    private const KeyModifiers Alt = KeyModifiers.Alt;
    private const KeyModifiers Shift = KeyModifiers.Shift;
    private const KeyModifiers Win = KeyModifiers.Win;

    public static ShortcutValidation Validate(KeyCombo combo)
    {
        var mods = combo.Modifiers;
        var key = combo.VirtualKey;
        var name = combo.DisplayString;

        if (VirtualKeys.IsModifierKey(key))
        {
            return ShortcutValidation.Invalid("Press a key together with the modifiers.");
        }
        if (key == VirtualKeys.Escape)
        {
            return ShortcutValidation.Invalid("Esc is used to cancel a capture. Choose a different key.");
        }

        var hasPrimaryModifier = (mods & (Ctrl | Alt | Win)) != 0;
        var standalone = combo.IsFunctionKey || key == VirtualKeys.PrintScreen;
        if (!hasPrimaryModifier && !standalone)
        {
            return ShortcutValidation.Invalid("Include Ctrl, Alt or Win so the shortcut doesn't get in the way of typing.");
        }

        if (mods == Ctrl && ReservedControlKeys.Contains(key))
        {
            return ShortcutValidation.Invalid($"{name} is a standard Windows shortcut used by most apps. Choose a different one.");
        }
        if (mods == Ctrl && key is VirtualKeys.Tab or VirtualKeys.Space)
        {
            return ShortcutValidation.Invalid($"{name} is used by apps and input methods. Choose a different one.");
        }
        if (mods == Alt && key is VirtualKeys.Tab or VirtualKeys.F4 or VirtualKeys.Space)
        {
            return ShortcutValidation.Invalid($"{name} is reserved by Windows. Choose a different one.");
        }
        if (mods == (Ctrl | Alt) && key == VirtualKeys.Delete)
        {
            return ShortcutValidation.Invalid($"{name} is reserved by Windows. Choose a different one.");
        }
        if (mods == Win && ReservedWinKeys.Contains(key))
        {
            return ShortcutValidation.Invalid($"{name} is reserved by Windows. Choose a different one.");
        }

        if (SystemFeature(combo) is { } feature)
        {
            return ShortcutValidation.Warning(
                $"Windows also uses {name} for {feature}. ShotMate may not receive it unless you turn that off.");
        }
        if (mods == Alt && key is (>= 0x30 and <= 0x39) or (>= 0x41 and <= 0x5A))
        {
            return ShortcutValidation.Warning($"{name} also triggers menu shortcuts in many apps.");
        }
        if ((mods & Win) != 0)
        {
            return ShortcutValidation.Warning($"Windows reserves many Win shortcuts. If {name} doesn't work, choose a different one.");
        }
        return ShortcutValidation.Ok;
    }

    /// <summary>Names the Windows feature bound to <paramref name="combo"/>, if it is a known system shortcut.</summary>
    private static string? SystemFeature(KeyCombo combo)
    {
        var mods = combo.Modifiers;
        var key = combo.VirtualKey;

        if (mods == (Win | Shift) && key == VirtualKeys.S) return "Snipping Tool";
        if (key == VirtualKeys.PrintScreen) return "screenshots";
        if (mods == Win && key == VirtualKeys.G) return "Xbox Game Bar";
        if (mods == (Win | Alt) && key is VirtualKeys.R or VirtualKeys.G) return "Xbox Game Bar";
        return null;
    }
}

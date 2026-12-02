using System.Text.Json.Serialization;

namespace ShotMate.Core;

/// <summary>Modifier bits. The values match the MOD_* flags of RegisterHotKey.</summary>
[Flags]
public enum KeyModifiers : uint
{
    None = 0,
    Alt = 0x1,
    Control = 0x2,
    Shift = 0x4,
    Win = 0x8,
}

/// <summary>Windows virtual-key codes used by shortcut validation and display.</summary>
public static class VirtualKeys
{
    public const uint Back = 0x08;
    public const uint Tab = 0x09;
    public const uint Return = 0x0D;
    public const uint Shift = 0x10;
    public const uint Control = 0x11;
    public const uint Menu = 0x12;
    public const uint Pause = 0x13;
    public const uint CapsLock = 0x14;
    public const uint Escape = 0x1B;
    public const uint Space = 0x20;
    public const uint PageUp = 0x21;
    public const uint PageDown = 0x22;
    public const uint End = 0x23;
    public const uint Home = 0x24;
    public const uint Left = 0x25;
    public const uint Up = 0x26;
    public const uint Right = 0x27;
    public const uint Down = 0x28;
    public const uint PrintScreen = 0x2C;
    public const uint Insert = 0x2D;
    public const uint Delete = 0x2E;
    public const uint LeftWin = 0x5B;
    public const uint RightWin = 0x5C;
    public const uint F1 = 0x70;
    public const uint F4 = 0x73;
    public const uint F24 = 0x87;
    public const uint NumLock = 0x90;
    public const uint ScrollLock = 0x91;
    public const uint LeftShift = 0xA0;
    public const uint RightMenu = 0xA5;

    public const uint A = 0x41, C = 0x43, D = 0x44, E = 0x45, F = 0x46, G = 0x47, I = 0x49, L = 0x4C, M = 0x4D,
        N = 0x4E, O = 0x4F, P = 0x50, R = 0x52, S = 0x53, T = 0x54, V = 0x56, W = 0x57, X = 0x58, Y = 0x59, Z = 0x5A;

    public static bool IsFunctionKey(uint key) => key is >= F1 and <= F24;

    /// <summary>Keys that are modifiers themselves and can never be the main key.</summary>
    public static bool IsModifierKey(uint key) =>
        key is Shift or Control or Menu or CapsLock or LeftWin or RightWin or (>= LeftShift and <= RightMenu);

    public static string NameOf(uint key)
    {
        if (key is >= 0x41 and <= 0x5A or >= 0x30 and <= 0x39) return ((char)key).ToString();
        if (IsFunctionKey(key)) return "F" + (key - F1 + 1);
        if (key is >= 0x60 and <= 0x69) return "Num " + (key - 0x60);

        return key switch
        {
            Back => "Backspace",
            Tab => "Tab",
            Return => "Enter",
            Pause => "Pause",
            Escape => "Esc",
            Space => "Space",
            PageUp => "Page Up",
            PageDown => "Page Down",
            End => "End",
            Home => "Home",
            Left => "Left",
            Up => "Up",
            Right => "Right",
            Down => "Down",
            PrintScreen => "Print Screen",
            Insert => "Insert",
            Delete => "Delete",
            0x6A => "Num *",
            0x6B => "Num +",
            0x6D => "Num -",
            0x6E => "Num .",
            0x6F => "Num /",
            NumLock => "Num Lock",
            ScrollLock => "Scroll Lock",
            0xBA => ";",
            0xBB => "=",
            0xBC => ",",
            0xBD => "-",
            0xBE => ".",
            0xBF => "/",
            0xC0 => "`",
            0xDB => "[",
            0xDC => "\\",
            0xDD => "]",
            0xDE => "'",
            _ => $"Key 0x{key:X2}",
        };
    }
}

/// <summary>A global shortcut: one virtual key plus modifiers.</summary>
public readonly struct KeyCombo : IEquatable<KeyCombo>
{
    public static readonly KeyCombo Default = new(VirtualKeys.S, KeyModifiers.Control | KeyModifiers.Shift);

    private const KeyModifiers AllModifiers = KeyModifiers.Alt | KeyModifiers.Control | KeyModifiers.Shift | KeyModifiers.Win;

    [JsonConstructor]
    public KeyCombo(uint virtualKey, KeyModifiers modifiers)
    {
        VirtualKey = virtualKey;
        Modifiers = modifiers & AllModifiers;
    }

    public uint VirtualKey { get; }

    public KeyModifiers Modifiers { get; }

    [JsonIgnore]
    public bool IsFunctionKey => VirtualKeys.IsFunctionKey(VirtualKey);

    /// <summary>Modifier names in the order Windows lists them: Ctrl, Alt, Shift, Win.</summary>
    public static IReadOnlyList<string> ModifierNames(KeyModifiers modifiers)
    {
        var names = new List<string>();
        if (modifiers.HasFlag(KeyModifiers.Control)) names.Add("Ctrl");
        if (modifiers.HasFlag(KeyModifiers.Alt)) names.Add("Alt");
        if (modifiers.HasFlag(KeyModifiers.Shift)) names.Add("Shift");
        if (modifiers.HasFlag(KeyModifiers.Win)) names.Add("Win");
        return names;
    }

    [JsonIgnore]
    public IReadOnlyList<string> KeyCaps => [.. ModifierNames(Modifiers), VirtualKeys.NameOf(VirtualKey)];

    [JsonIgnore]
    public string DisplayString => string.Join("+", KeyCaps);

    public bool Equals(KeyCombo other) => VirtualKey == other.VirtualKey && Modifiers == other.Modifiers;

    public override bool Equals(object? obj) => obj is KeyCombo other && Equals(other);

    public override int GetHashCode() => HashCode.Combine(VirtualKey, Modifiers);

    public static bool operator ==(KeyCombo left, KeyCombo right) => left.Equals(right);

    public static bool operator !=(KeyCombo left, KeyCombo right) => !left.Equals(right);

    public override string ToString() => DisplayString;
}

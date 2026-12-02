using ShotMate.Core;
using Xunit;

namespace ShotMate.Core.Tests;

public class ShortcutValidatorTests
{
    private const KeyModifiers Ctrl = KeyModifiers.Control;
    private const KeyModifiers Alt = KeyModifiers.Alt;
    private const KeyModifiers Shift = KeyModifiers.Shift;
    private const KeyModifiers Win = KeyModifiers.Win;

    private static ShortcutValidationKind Kind(uint key, KeyModifiers mods) =>
        ShortcutValidator.Validate(new KeyCombo(key, mods)).Kind;

    [Fact]
    public void DefaultShortcutIsValid()
    {
        Assert.Equal("Ctrl+Shift+S", KeyCombo.Default.DisplayString);
        Assert.Equal(ShortcutValidationKind.Ok, ShortcutValidator.Validate(KeyCombo.Default).Kind);
    }

    [Theory]
    [InlineData(VirtualKeys.Shift)]
    [InlineData(VirtualKeys.Control)]
    [InlineData(VirtualKeys.Menu)]
    [InlineData(VirtualKeys.LeftWin)]
    [InlineData(VirtualKeys.LeftShift)]
    public void ModifierOnlyIsRejected(uint key)
    {
        Assert.Equal(ShortcutValidationKind.Invalid, Kind(key, Ctrl));
    }

    [Fact]
    public void EscapeIsRejected()
    {
        Assert.Equal(ShortcutValidationKind.Invalid, Kind(VirtualKeys.Escape, Ctrl | Shift));
    }

    [Theory]
    [InlineData(VirtualKeys.A, KeyModifiers.None)]
    [InlineData(VirtualKeys.S, Shift)]
    [InlineData(0x31, Shift)]
    [InlineData(VirtualKeys.Space, KeyModifiers.None)]
    public void ShortcutsWithoutCtrlAltWinAreRejected(uint key, KeyModifiers mods)
    {
        Assert.Equal(ShortcutValidationKind.Invalid, Kind(key, mods));
    }

    [Fact]
    public void FunctionKeysWorkOnTheirOwn()
    {
        Assert.Equal(ShortcutValidationKind.Ok, Kind(VirtualKeys.F1 + 8, KeyModifiers.None)); // F9
        Assert.Equal(ShortcutValidationKind.Ok, Kind(VirtualKeys.F24, KeyModifiers.None));
        Assert.Equal(ShortcutValidationKind.Ok, Kind(VirtualKeys.F1 + 11, Shift)); // Shift+F12
    }

    [Theory]
    [InlineData(VirtualKeys.C)]
    [InlineData(VirtualKeys.V)]
    [InlineData(VirtualKeys.X)]
    [InlineData(VirtualKeys.Z)]
    [InlineData(VirtualKeys.A)]
    [InlineData(VirtualKeys.S)]
    [InlineData(VirtualKeys.W)]
    [InlineData(VirtualKeys.T)]
    public void ReservedPlainCtrlCombosAreRejected(uint key)
    {
        Assert.Equal(ShortcutValidationKind.Invalid, Kind(key, Ctrl));
        Assert.Equal(ShortcutValidationKind.Ok, Kind(key, Ctrl | Shift));
    }

    [Fact]
    public void ReservedWindowsCombosAreRejected()
    {
        Assert.Equal(ShortcutValidationKind.Invalid, Kind(VirtualKeys.Tab, Alt));
        Assert.Equal(ShortcutValidationKind.Invalid, Kind(VirtualKeys.F4, Alt));
        Assert.Equal(ShortcutValidationKind.Invalid, Kind(VirtualKeys.L, Win));
        Assert.Equal(ShortcutValidationKind.Invalid, Kind(VirtualKeys.D, Win));
        Assert.Equal(ShortcutValidationKind.Invalid, Kind(VirtualKeys.Delete, Ctrl | Alt));
    }

    [Fact]
    public void KnownWindowsShortcutsWarnButStayUsable()
    {
        var snip = ShortcutValidator.Validate(new KeyCombo(VirtualKeys.S, Win | Shift));
        Assert.Equal(ShortcutValidationKind.Warning, snip.Kind);
        Assert.Contains("Snipping Tool", snip.Message);

        Assert.Equal(ShortcutValidationKind.Warning, Kind(VirtualKeys.PrintScreen, KeyModifiers.None));
        Assert.Equal(ShortcutValidationKind.Warning, Kind(VirtualKeys.PrintScreen, Ctrl));
        Assert.Equal(ShortcutValidationKind.Warning, Kind(VirtualKeys.G, Win));
    }

    [Fact]
    public void CommonCustomShortcutsAreFine()
    {
        Assert.Equal(ShortcutValidationKind.Ok, Kind(0x32, Ctrl | Shift)); // Ctrl+Shift+2
        Assert.Equal(ShortcutValidationKind.Ok, Kind(VirtualKeys.S, Ctrl | Alt));
    }

    [Fact]
    public void DisplayStringListsModifiersInWindowsOrder()
    {
        Assert.Equal("Ctrl+Alt+Shift+Win+F5", new KeyCombo(VirtualKeys.F1 + 4, Win | Shift | Alt | Ctrl).DisplayString);
        Assert.Equal("Alt+Print Screen", new KeyCombo(VirtualKeys.PrintScreen, Alt).DisplayString);
        Assert.Equal(new[] { "Ctrl", "Space" }, new KeyCombo(VirtualKeys.Space, Ctrl).KeyCaps);
    }
}

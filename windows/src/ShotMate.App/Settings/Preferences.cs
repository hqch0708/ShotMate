using System.IO;
using ShotMate.Core;

namespace ShotMate.Settings;

/// <summary>The app-wide settings instance, persisted to %APPDATA%\ShotMate\settings.json.</summary>
internal static class Preferences
{
    private static readonly SettingsStore Store = new(SettingsStore.DefaultPath);

    public static AppSettings Current { get; private set; } = new();

    public static bool IsFirstRun { get; private set; }

    public static void Load()
    {
        IsFirstRun = !Store.FileExists;
        Current = Store.Load();
    }

    /// <summary>Settings are a convenience, so a failed write (read-only profile, full disk) is not worth interrupting the user for.</summary>
    public static void Save()
    {
        try
        {
            Store.Save(Current);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            System.Diagnostics.Debug.WriteLine($"ShotMate: couldn't save settings: {ex.Message}");
        }
    }
}

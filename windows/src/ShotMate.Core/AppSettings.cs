using System.Text.Json;
using System.Text.Json.Serialization;
using ShotMate.Core.Annotations;

namespace ShotMate.Core;

public enum AfterCaptureAction { Copy, Save, CopyAndSave }

public static class AfterCaptureActions
{
    public static string Title(this AfterCaptureAction action) => action switch
    {
        AfterCaptureAction.Copy => "Copy to Clipboard",
        AfterCaptureAction.Save => "Save to File",
        _ => "Copy + Save",
    };

    /// <summary>Label of the toolbar's primary button.</summary>
    public static string ButtonTitle(this AfterCaptureAction action) => action switch
    {
        AfterCaptureAction.Copy => "Copy",
        AfterCaptureAction.Save => "Save",
        _ => "Copy & Save",
    };
}

/// <summary>The handful of user preferences ShotMate keeps, persisted as JSON.</summary>
public sealed class AppSettings
{
    public KeyCombo Shortcut { get; set; } = KeyCombo.Default;

    public AfterCaptureAction AfterCapture { get; set; } = AfterCaptureAction.Copy;

    public string? LastSaveDirectory { get; set; }

    public AnnotationColor AnnotationColor { get; set; } = AnnotationColor.Red;

    public LineWeight LineWeight { get; set; } = LineWeight.Medium;

    /// <summary>Set once Launch at Login has been switched on by default, so a later opt-out sticks.</summary>
    public bool LaunchAtLoginInitialized { get; set; }

    public bool WelcomeShown { get; set; }
}

/// <summary>Reads and writes <see cref="AppSettings"/>; a missing or corrupt file yields defaults.</summary>
public sealed class SettingsStore
{
    private static readonly JsonSerializerOptions Options = new()
    {
        WriteIndented = true,
        Converters = { new JsonStringEnumConverter() },
    };

    public SettingsStore(string path)
    {
        Path = path;
    }

    public string Path { get; }

    public bool FileExists => File.Exists(Path);

    public static string DefaultPath =>
        System.IO.Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "ShotMate", "settings.json");

    public AppSettings Load()
    {
        try
        {
            if (!File.Exists(Path)) return new AppSettings();
            var settings = JsonSerializer.Deserialize<AppSettings>(File.ReadAllText(Path), Options) ?? new AppSettings();
            if (ShortcutValidator.Validate(settings.Shortcut).Kind == ShortcutValidationKind.Invalid)
            {
                settings.Shortcut = KeyCombo.Default;
            }
            return settings;
        }
        catch (Exception ex) when (ex is JsonException or IOException or UnauthorizedAccessException or NotSupportedException)
        {
            return new AppSettings();
        }
    }

    public void Save(AppSettings settings)
    {
        var directory = System.IO.Path.GetDirectoryName(Path);
        if (!string.IsNullOrEmpty(directory)) Directory.CreateDirectory(directory);

        var temp = Path + ".tmp";
        File.WriteAllText(temp, JsonSerializer.Serialize(settings, Options));
        File.Move(temp, Path, overwrite: true);
    }
}

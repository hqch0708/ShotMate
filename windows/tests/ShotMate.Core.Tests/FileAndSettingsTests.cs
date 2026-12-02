using ShotMate.Core;
using ShotMate.Core.Annotations;
using Xunit;

namespace ShotMate.Core.Tests;

public class FileAndSettingsTests : IDisposable
{
    private readonly string directory = Path.Combine(AppContext.BaseDirectory, "settings-" + Guid.NewGuid().ToString("N"));

    public void Dispose()
    {
        if (Directory.Exists(directory)) Directory.Delete(directory, recursive: true);
    }

    [Fact]
    public void DefaultFileNameUsesTheMacFormat()
    {
        Assert.Equal("ShotMate 2026-12-02 at 10.23.37.png", FileNaming.DefaultFileName(new DateTime(2026, 12, 2, 10, 23, 37)));
        Assert.Equal("ShotMate 2026-01-05 at 07.08.09.png", FileNaming.DefaultFileName(new DateTime(2026, 1, 5, 7, 8, 9)));
    }

    [Fact]
    public void UniquePathAddsCountersUntilFree()
    {
        var taken = new HashSet<string>
        {
            Path.Combine("dir", "a.png"),
            Path.Combine("dir", "a (2).png"),
            Path.Combine("dir", "a (3).png"),
        };

        Assert.Equal(Path.Combine("dir", "b.png"), FileNaming.UniquePath("dir", "b.png", taken.Contains));
        Assert.Equal(Path.Combine("dir", "a (4).png"), FileNaming.UniquePath("dir", "a.png", taken.Contains));
    }

    [Fact]
    public void SettingsRoundTrip()
    {
        var store = new SettingsStore(Path.Combine(directory, "nested", "settings.json"));
        Assert.False(store.FileExists);

        var settings = new AppSettings
        {
            Shortcut = new KeyCombo(0x32, KeyModifiers.Control | KeyModifiers.Alt),
            AfterCapture = AfterCaptureAction.CopyAndSave,
            LastSaveDirectory = @"C:\Shots",
            AnnotationColor = AnnotationColor.Blue,
            LineWeight = LineWeight.Thick,
            LaunchAtLoginInitialized = true,
        };
        store.Save(settings);

        var loaded = store.Load();
        Assert.True(store.FileExists);
        Assert.Equal(settings.Shortcut, loaded.Shortcut);
        Assert.Equal(AfterCaptureAction.CopyAndSave, loaded.AfterCapture);
        Assert.Equal(@"C:\Shots", loaded.LastSaveDirectory);
        Assert.Equal(AnnotationColor.Blue, loaded.AnnotationColor);
        Assert.Equal(LineWeight.Thick, loaded.LineWeight);
        Assert.True(loaded.LaunchAtLoginInitialized);
    }

    [Fact]
    public void MissingCorruptOrInvalidSettingsFallBackToDefaults()
    {
        Directory.CreateDirectory(directory);
        var path = Path.Combine(directory, "settings.json");
        var store = new SettingsStore(path);

        Assert.Equal(KeyCombo.Default, store.Load().Shortcut);

        File.WriteAllText(path, "{ not json");
        Assert.Equal(AfterCaptureAction.Copy, store.Load().AfterCapture);

        store.Save(new AppSettings { Shortcut = new KeyCombo(VirtualKeys.A, KeyModifiers.None), AfterCapture = AfterCaptureAction.Save });
        var loaded = store.Load();
        Assert.Equal(KeyCombo.Default, loaded.Shortcut); // a shortcut that would break typing is dropped
        Assert.Equal(AfterCaptureAction.Save, loaded.AfterCapture);
    }
}

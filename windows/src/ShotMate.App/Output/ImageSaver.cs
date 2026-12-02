using System.IO;
using System.Windows;
using Microsoft.Win32;
using ShotMate.Core;
using ShotMate.Settings;

namespace ShotMate.Output;

internal sealed class SaveException : UserFacingException
{
    public SaveException(string message) : base(message)
    {
    }
}

/// <summary>Writes screenshots as PNG files, remembering the last folder used.</summary>
internal static class ImageSaver
{
    internal abstract record PanelResult
    {
        public sealed record Saved(string Path) : PanelResult;

        public sealed record Cancelled : PanelResult;
    }

    public static string DefaultDirectory
    {
        get
        {
            var last = Preferences.Current.LastSaveDirectory;
            if (!string.IsNullOrEmpty(last) && Directory.Exists(last)) return last;
            var desktop = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
            return Directory.Exists(desktop) ? desktop : Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        }
    }

    /// <summary>Saves without asking, using the last folder (Desktop by default).</summary>
    public static string SaveToDefaultLocation(RenderedScreenshot screenshot)
    {
        var path = FileNaming.UniquePath(DefaultDirectory, FileNaming.DefaultFileName(DateTime.Now), File.Exists);
        Write(screenshot, path);
        return path;
    }

    /// <summary>The standard save dialog. Throws <see cref="SaveException"/> if the file can't be written.</summary>
    public static PanelResult SaveWithDialog(RenderedScreenshot screenshot, Window? owner)
    {
        var dialog = new SaveFileDialog
        {
            Title = "Save Screenshot",
            Filter = "PNG image (*.png)|*.png",
            DefaultExt = ".png",
            AddExtension = true,
            OverwritePrompt = true,
            InitialDirectory = DefaultDirectory,
            FileName = FileNaming.DefaultFileName(DateTime.Now),
        };

        var accepted = owner is null ? dialog.ShowDialog() : dialog.ShowDialog(owner);
        if (accepted != true) return new PanelResult.Cancelled();

        Write(screenshot, dialog.FileName);
        Preferences.Current.LastSaveDirectory = Path.GetDirectoryName(dialog.FileName);
        Preferences.Save();
        return new PanelResult.Saved(dialog.FileName);
    }

    private static void Write(RenderedScreenshot screenshot, string path)
    {
        try
        {
            var temp = path + ".tmp";
            File.WriteAllBytes(temp, screenshot.PngData);
            File.Move(temp, path, overwrite: true);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            var folder = Path.GetFileName(Path.GetDirectoryName(path)) is { Length: > 0 } name ? name : path;
            throw new SaveException($"ShotMate couldn't save to “{folder}”. Check that the folder exists and you can write to it.");
        }
    }
}

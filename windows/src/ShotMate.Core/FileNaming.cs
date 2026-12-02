using System.Globalization;

namespace ShotMate.Core;

public static class FileNaming
{
    /// <summary>"ShotMate 2026-12-02 at 10.23.37.png"</summary>
    public static string DefaultFileName(DateTime date) =>
        "ShotMate " + date.ToString("yyyy-MM-dd 'at' HH.mm.ss", CultureInfo.InvariantCulture) + ".png";

    /// <summary>Appends " (2)", " (3)", … until <paramref name="exists"/> reports the path as free.</summary>
    public static string UniquePath(string directory, string fileName, Func<string, bool> exists)
    {
        var candidate = Path.Combine(directory, fileName);
        var baseName = Path.GetFileNameWithoutExtension(fileName);
        var extension = Path.GetExtension(fileName);
        for (var index = 2; exists(candidate); index++)
        {
            candidate = Path.Combine(directory, $"{baseName} ({index}){extension}");
        }
        return candidate;
    }
}

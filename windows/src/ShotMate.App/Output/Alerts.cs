using ShotMate.Native;

namespace ShotMate.Output;

/// <summary>Plain-language error dialogs.</summary>
internal static class Alerts
{
    public static void Show(Exception error)
    {
        var message = error is UserFacingException ? error.Message : "Something went wrong. Please try again.";
        System.Diagnostics.Debug.WriteLine($"ShotMate error: {error}");
        Show("ShotMate", message);
    }

    /// <summary>Topmost and foreground, so it can't end up hidden behind the app the user just left.</summary>
    public static void Show(string title, string message) =>
        NativeMethods.MessageBox(IntPtr.Zero, message, title,
            NativeMethods.MB_OK | NativeMethods.MB_ICONWARNING | NativeMethods.MB_SETFOREGROUND | NativeMethods.MB_TOPMOST);
}

/// <summary>An error whose message is safe and helpful to show to the user as-is.</summary>
internal class UserFacingException : Exception
{
    public UserFacingException(string message) : base(message)
    {
    }
}

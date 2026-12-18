using Windows.Win32;
using Windows.Win32.Foundation;

namespace AutoClicker.Win32;

public static class WindowDpiHelper
{
    public static double GetScaleFactor(nint windowHandle)
    {
        var dpi = PInvoke.GetDpiForWindow((HWND)windowHandle);
        return dpi > 0 ? dpi / 96.0 : 1.0;
    }
}

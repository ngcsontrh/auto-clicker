using Windows.Win32;

namespace AutoClicker.Win32;

public static class ProcessMemoryHelper
{
    public static bool TrimWorkingSet()
    {
        var processHandle = PInvoke.GetCurrentProcess();
        return PInvoke.SetProcessWorkingSetSizeEx(
            processHandle,
            nuint.MaxValue,
            nuint.MaxValue,
            default);
    }
}

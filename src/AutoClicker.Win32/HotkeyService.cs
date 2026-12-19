using System.ComponentModel;
using System.Globalization;
using System.Runtime.InteropServices;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.Input.KeyboardAndMouse;
using Windows.Win32.UI.Shell;

namespace AutoClicker.Win32;

public sealed class HotkeyService : IHotkeyService, IDisposable
{
    private const int StartStopHotkeyId = 1;

    private readonly SUBCLASSPROC _windowSubclassProc;
    private nint _windowHandle;
    private VIRTUAL_KEY? _registeredKey;
    private bool _disposed;

    public HotkeyService()
    {
        _windowSubclassProc = WindowSubclassProc;
    }

    public string Key { get; private set; } = "F6";

    public bool IsRegistered => _registeredKey.HasValue;

    public bool IsListening { get; private set; }

    public event EventHandler? HotkeyPressed;

    public static bool IsValidFunctionKey(string? key) =>
        key is "F1" or "F2" or "F3" or "F4" or "F5" or "F6" or
            "F7" or "F8" or "F9" or "F10" or "F11" or "F12";

    public bool TryInitialize(nint windowHandle, out string errorMessage)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);

        if (IsListening)
        {
            if (!IsRegistered)
            {
                return TryRegister(ParseHotkeyKey(Key), out errorMessage);
            }

            errorMessage = string.Empty;
            return true;
        }

        _windowHandle = windowHandle;
        if (!PInvoke.SetWindowSubclass(
                (HWND)_windowHandle,
                _windowSubclassProc,
                (nuint)StartStopHotkeyId,
                0))
        {
            errorMessage = $"Could not listen for the global hotkey: {new Win32Exception(Marshal.GetLastPInvokeError()).Message}";
            return false;
        }

        IsListening = true;
        return TryRegister(ParseHotkeyKey(Key), out errorMessage);
    }

    public bool TrySetKey(string key, out string errorMessage)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);

        if (!IsValidFunctionKey(key))
        {
            errorMessage = "Select a valid hotkey from F1 through F12.";
            return false;
        }

        var virtualKey = ParseHotkeyKey(key);
        if (IsListening && !TryRegister(virtualKey, out errorMessage))
        {
            return false;
        }

        Key = key;
        errorMessage = string.Empty;
        return true;
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;
        CleanupWindowHook((HWND)_windowHandle, (nuint)StartStopHotkeyId);
        _windowHandle = 0;
    }

    private static VIRTUAL_KEY ParseHotkeyKey(string key)
    {
        var keyNumber = int.Parse(key.AsSpan(1), NumberStyles.Integer, CultureInfo.InvariantCulture);
        return (VIRTUAL_KEY)((int)VIRTUAL_KEY.VK_F1 + keyNumber - 1);
    }

    private void CleanupWindowHook(HWND windowHandle, nuint subclassId)
    {
        if (IsRegistered && windowHandle != HWND.Null)
        {
            _ = PInvoke.UnregisterHotKey(windowHandle, StartStopHotkeyId);
            _registeredKey = null;
        }

        if (IsListening && windowHandle != HWND.Null)
        {
            _ = PInvoke.RemoveWindowSubclass(windowHandle, _windowSubclassProc, subclassId);
            IsListening = false;
        }
    }

    private LRESULT WindowSubclassProc(
        HWND windowHandle,
        uint message,
        WPARAM wParam,
        LPARAM lParam,
        nuint subclassId,
        nuint refData)
    {
        if (message == PInvoke.WM_HOTKEY && (nuint)wParam == (nuint)StartStopHotkeyId)
        {
            HotkeyPressed?.Invoke(this, EventArgs.Empty);
            return (LRESULT)(nint)0;
        }

        if (message == PInvoke.WM_NCDESTROY && IsListening)
        {
            CleanupWindowHook(windowHandle, subclassId);
        }

        return PInvoke.DefSubclassProc(windowHandle, message, wParam, lParam);
    }

    private bool TryRegister(VIRTUAL_KEY key, out string errorMessage)
    {
        var previousKey = _registeredKey;
        if (IsRegistered &&
            !PInvoke.UnregisterHotKey((HWND)_windowHandle, StartStopHotkeyId))
        {
            errorMessage = $"Could not unregister the previous hotkey: {new Win32Exception(Marshal.GetLastPInvokeError()).Message}";
            return false;
        }

        _registeredKey = null;

        if (PInvoke.RegisterHotKey(
                (HWND)_windowHandle,
                StartStopHotkeyId,
                HOT_KEY_MODIFIERS.MOD_NOREPEAT,
                (uint)key))
        {
            _registeredKey = key;
            errorMessage = string.Empty;
            return true;
        }

        errorMessage = $"Could not register {key} as a global hotkey: {new Win32Exception(Marshal.GetLastPInvokeError()).Message}";
        if (previousKey.HasValue)
        {
            if (PInvoke.RegisterHotKey(
                    (HWND)_windowHandle,
                    StartStopHotkeyId,
                    HOT_KEY_MODIFIERS.MOD_NOREPEAT,
                    (uint)previousKey.Value))
            {
                _registeredKey = previousKey;
            }
            else
            {
                errorMessage += $" The previous hotkey could not be restored: {new Win32Exception(Marshal.GetLastPInvokeError()).Message}";
            }
        }

        return false;
    }
}

using System.ComponentModel;
using System.Drawing;
using System.Runtime.InteropServices;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.Input.KeyboardAndMouse;
using Windows.Win32.UI.WindowsAndMessaging;

namespace AutoClicker.Win32;

public sealed class MouseService : IMouseService
{
    internal static readonly TimeSpan DefaultButtonHoldDuration = TimeSpan.FromMilliseconds(25);
    internal static readonly TimeSpan DefaultDoubleClickGap = TimeSpan.FromMilliseconds(25);

    private readonly Func<Point, bool> _setCursorPos;
    private readonly Func<(int Left, int Top, int Width, int Height)> _getVirtualScreenBounds;
    private readonly Func<int, int, uint, bool> _sendMouseInput;
    private readonly Action<TimeSpan> _sleep;
    private readonly Func<TimeSpan, CancellationToken, Task> _delayAsync;
    private readonly TimeSpan _buttonHoldDuration;
    private readonly TimeSpan _doubleClickGap;
    private int _isPickingLocation;

    public MouseService()
        : this(
            SetCursorPosCore,
            GetVirtualScreenBoundsCore,
            SendMouseInputCore,
            Thread.Sleep,
            static (delay, cancellationToken) => Task.Delay(delay, cancellationToken),
            DefaultButtonHoldDuration,
            DefaultDoubleClickGap)
    {
    }

    internal MouseService(
        Func<Point, bool> setCursorPos,
        Func<(int Left, int Top, int Width, int Height)> getVirtualScreenBounds,
        Func<int, int, uint, bool> sendMouseInput,
        Action<TimeSpan> sleep,
        Func<TimeSpan, CancellationToken, Task> delayAsync,
        TimeSpan buttonHoldDuration,
        TimeSpan doubleClickGap)
    {
        _setCursorPos = setCursorPos;
        _getVirtualScreenBounds = getVirtualScreenBounds;
        _sendMouseInput = sendMouseInput;
        _sleep = sleep;
        _delayAsync = delayAsync;
        _buttonHoldDuration = buttonHoldDuration;
        _doubleClickGap = doubleClickGap;
    }

    public async Task<Point> PickLocationAsync(CancellationToken cancellationToken)
    {
        if (Interlocked.Exchange(ref _isPickingLocation, 1) != 0)
        {
            throw new InvalidOperationException("A location is already being picked.");
        }

        var completion = new TaskCompletionSource<Point>(TaskCreationOptions.RunContinuationsAsynchronously);
        var suppressLeftButtonUp = false;
        HOOKPROC? mouseHookProcedure = null;
        HOOKPROC? keyboardHookProcedure = null;
        UnhookWindowsHookExSafeHandle? mouseHook = null;
        UnhookWindowsHookExSafeHandle? keyboardHook = null;

        try
        {
            cancellationToken.ThrowIfCancellationRequested();

            mouseHookProcedure = (code, wParam, lParam) =>
            {
                if (code == PInvoke.HC_ACTION && (nuint)wParam == PInvoke.WM_LBUTTONUP)
                {
                    if (suppressLeftButtonUp)
                    {
                        suppressLeftButtonUp = false;
                        var mouseData = Marshal.PtrToStructure<MSLLHOOKSTRUCT>((nint)lParam);
                        _ = completion.TrySetResult(new Point(mouseData.pt.X, mouseData.pt.Y));
                        return (LRESULT)(nint)1;
                    }
                }
                else if (code == PInvoke.HC_ACTION && (nuint)wParam == PInvoke.WM_LBUTTONDOWN)
                {
                    suppressLeftButtonUp = true;
                    return (LRESULT)(nint)1;
                }

                return PInvoke.CallNextHookEx(
                    mouseHook is null ? default : (HHOOK)mouseHook.DangerousGetHandle(),
                    code,
                    wParam,
                    lParam);
            };

            keyboardHookProcedure = (code, wParam, lParam) =>
            {
                if (code == PInvoke.HC_ACTION &&
                    ((nuint)wParam == PInvoke.WM_KEYDOWN || (nuint)wParam == PInvoke.WM_SYSKEYDOWN) &&
                    Marshal.PtrToStructure<KBDLLHOOKSTRUCT>((nint)lParam).vkCode == (uint)VIRTUAL_KEY.VK_ESCAPE)
                {
                    _ = completion.TrySetCanceled(cancellationToken);
                    return (LRESULT)(nint)1;
                }

                return PInvoke.CallNextHookEx(
                    keyboardHook is null ? default : (HHOOK)keyboardHook.DangerousGetHandle(),
                    code,
                    wParam,
                    lParam);
            };

            mouseHook = PInvoke.SetWindowsHookEx(
                WINDOWS_HOOK_ID.WH_MOUSE_LL,
                mouseHookProcedure,
                default,
                0);
            if (mouseHook.IsInvalid)
            {
                throw new Win32Exception(Marshal.GetLastPInvokeError(), "Could not start the location picker.");
            }

            keyboardHook = PInvoke.SetWindowsHookEx(
                WINDOWS_HOOK_ID.WH_KEYBOARD_LL,
                keyboardHookProcedure,
                default,
                0);
            if (keyboardHook.IsInvalid)
            {
                throw new Win32Exception(Marshal.GetLastPInvokeError(), "Could not enable Escape cancellation.");
            }

            using var cancellationRegistration = cancellationToken.Register(
                () => _ = completion.TrySetCanceled(cancellationToken));
            return await completion.Task.ConfigureAwait(false);
        }
        finally
        {
            try
            {
                keyboardHook?.Dispose();
                mouseHook?.Dispose();
            }
            finally
            {
                GC.KeepAlive(mouseHookProcedure);
                GC.KeepAlive(keyboardHookProcedure);
                Volatile.Write(ref _isPickingLocation, 0);
            }
        }
    }

    public void Click(MouseButton button, MouseClickType clickType, Point? position = null)
    {
        var (downFlag, upFlag) = GetMouseButtonFlags(button);
        var clickCount = GetClickCount(clickType);

        if (position is Point targetPosition)
        {
            MoveCursorTo(targetPosition);
        }

        for (var index = 0; index < clickCount; index++)
        {
            SendMouseInputOrThrow(0, 0, downFlag, "Windows did not accept the mouse button press event.");

            var releaseFailed = false;
            try
            {
                if (_buttonHoldDuration > TimeSpan.Zero)
                {
                    _sleep(_buttonHoldDuration);
                }
            }
            finally
            {
                releaseFailed = !_sendMouseInput(0, 0, (uint)upFlag);
            }

            if (releaseFailed)
            {
                throw new InvalidOperationException("Windows did not accept the mouse button release event.");
            }

            if (index + 1 < clickCount && _doubleClickGap > TimeSpan.Zero)
            {
                _sleep(_doubleClickGap);
            }
        }
    }

    public async Task ClickAsync(
        MouseButton button,
        MouseClickType clickType,
        Point? position = null,
        CancellationToken cancellationToken = default)
    {
        var (downFlag, upFlag) = GetMouseButtonFlags(button);
        var clickCount = GetClickCount(clickType);
        cancellationToken.ThrowIfCancellationRequested();

        if (position is Point targetPosition)
        {
            MoveCursorTo(targetPosition);
        }

        for (var index = 0; index < clickCount; index++)
        {
            cancellationToken.ThrowIfCancellationRequested();
            SendMouseInputOrThrow(0, 0, downFlag, "Windows did not accept the mouse button press event.");

            var releaseFailed = false;
            try
            {
                if (_buttonHoldDuration > TimeSpan.Zero)
                {
                    await _delayAsync(_buttonHoldDuration, cancellationToken).ConfigureAwait(false);
                }
            }
            finally
            {
                releaseFailed = !_sendMouseInput(0, 0, (uint)upFlag);
            }

            if (releaseFailed)
            {
                throw new InvalidOperationException("Windows did not accept the mouse button release event.");
            }

            if (index + 1 < clickCount && _doubleClickGap > TimeSpan.Zero)
            {
                await _delayAsync(_doubleClickGap, cancellationToken).ConfigureAwait(false);
            }
        }
    }

    public Point GetCursorPosition()
    {
        if (!PInvoke.GetCursorPos(out var cursorPosition))
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }

        return new Point(cursorPosition.X, cursorPosition.Y);
    }

    internal static (int Dx, int Dy) NormalizeAbsoluteCoordinates(
        Point screenPosition,
        int virtualLeft,
        int virtualTop,
        int virtualWidth,
        int virtualHeight)
    {
        var normalizedX = NormalizeAxis(screenPosition.X, virtualLeft, virtualWidth);
        var normalizedY = NormalizeAxis(screenPosition.Y, virtualTop, virtualHeight);
        return (normalizedX, normalizedY);
    }

    private static (MOUSE_EVENT_FLAGS DownFlag, MOUSE_EVENT_FLAGS UpFlag) GetMouseButtonFlags(MouseButton button) =>
        button switch
        {
            MouseButton.Left => (MOUSE_EVENT_FLAGS.MOUSEEVENTF_LEFTDOWN, MOUSE_EVENT_FLAGS.MOUSEEVENTF_LEFTUP),
            MouseButton.Right => (MOUSE_EVENT_FLAGS.MOUSEEVENTF_RIGHTDOWN, MOUSE_EVENT_FLAGS.MOUSEEVENTF_RIGHTUP),
            MouseButton.Middle => (MOUSE_EVENT_FLAGS.MOUSEEVENTF_MIDDLEDOWN, MOUSE_EVENT_FLAGS.MOUSEEVENTF_MIDDLEUP),
            _ => throw new ArgumentOutOfRangeException(nameof(button))
        };

    private static int GetClickCount(MouseClickType clickType) =>
        clickType switch
        {
            MouseClickType.SingleClick => 1,
            MouseClickType.DoubleClick => 2,
            _ => throw new ArgumentOutOfRangeException(nameof(clickType))
        };

    private static int NormalizeAxis(int coordinate, int origin, int size)
    {
        if (size <= 0)
        {
            return 0;
        }

        var normalized = (int)Math.Floor(((coordinate - origin) + 0.5) * 65536.0 / size);
        return Math.Clamp(normalized, 0, 65535);
    }

    private static bool SetCursorPosCore(Point position) =>
        PInvoke.SetCursorPos(position.X, position.Y);

    private static (int Left, int Top, int Width, int Height) GetVirtualScreenBoundsCore() =>
        (
            PInvoke.GetSystemMetrics(SYSTEM_METRICS_INDEX.SM_XVIRTUALSCREEN),
            PInvoke.GetSystemMetrics(SYSTEM_METRICS_INDEX.SM_YVIRTUALSCREEN),
            PInvoke.GetSystemMetrics(SYSTEM_METRICS_INDEX.SM_CXVIRTUALSCREEN),
            PInvoke.GetSystemMetrics(SYSTEM_METRICS_INDEX.SM_CYVIRTUALSCREEN)
        );

    private static bool SendMouseInputCore(int dx, int dy, uint flags)
    {
        var input = CreateMouseInput(dx, dy, (MOUSE_EVENT_FLAGS)flags);
        unsafe
        {
            return PInvoke.SendInput(1, &input, Marshal.SizeOf<INPUT>()) == 1;
        }
    }

    private static INPUT CreateMouseInput(int dx, int dy, MOUSE_EVENT_FLAGS flags)
    {
        return new INPUT
        {
            type = INPUT_TYPE.INPUT_MOUSE,
            Anonymous =
            {
                mi = new MOUSEINPUT
                {
                    dx = dx,
                    dy = dy,
                    dwFlags = flags
                }
            }
        };
    }

    private void MoveCursorTo(Point targetPosition)
    {
        if (!_setCursorPos(targetPosition))
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }

        var (virtualLeft, virtualTop, virtualWidth, virtualHeight) = _getVirtualScreenBounds();
        if (virtualWidth > 0 && virtualHeight > 0)
        {
            var (dx, dy) = NormalizeAbsoluteCoordinates(
                targetPosition,
                virtualLeft,
                virtualTop,
                virtualWidth,
                virtualHeight);
            SendMouseInputOrThrow(
                dx,
                dy,
                MOUSE_EVENT_FLAGS.MOUSEEVENTF_MOVE |
                MOUSE_EVENT_FLAGS.MOUSEEVENTF_ABSOLUTE |
                MOUSE_EVENT_FLAGS.MOUSEEVENTF_VIRTUALDESK,
                "Windows did not accept the mouse move input event.");
        }
    }

    private void SendMouseInputOrThrow(int dx, int dy, MOUSE_EVENT_FLAGS flags, string errorMessage)
    {
        if (!_sendMouseInput(dx, dy, (uint)flags))
        {
            throw new InvalidOperationException(errorMessage);
        }
    }
}

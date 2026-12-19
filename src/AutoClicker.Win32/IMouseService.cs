using System.Drawing;

namespace AutoClicker.Win32;

public interface IMouseService
{
    /// <summary>Returns the current cursor position in screen pixels.</summary>
    Point GetCursorPosition();

    /// <summary>
    /// Performs a single or double click. If <paramref name="position"/> is null,
    /// clicks at the current cursor position.
    /// </summary>
    void Click(MouseButton button, MouseClickType clickType, Point? position = null);

    /// <summary>
    /// Performs a single or double click asynchronously, holding each button press briefly
    /// so frame-polled and fullscreen games reliably register the input.
    /// </summary>
    Task ClickAsync(
        MouseButton button,
        MouseClickType clickType,
        Point? position = null,
        CancellationToken cancellationToken = default);

    /// <summary>Waits for a screen location to be selected with the left mouse button.</summary>
    Task<Point> PickLocationAsync(CancellationToken cancellationToken);
}

public enum MouseButton
{
    Left,
    Right,
    Middle
}

public enum MouseClickType
{
    SingleClick,
    DoubleClick
}

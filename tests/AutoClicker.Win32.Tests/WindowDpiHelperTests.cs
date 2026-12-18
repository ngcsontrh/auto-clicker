namespace AutoClicker.Win32.Tests;

public sealed class WindowDpiHelperTests
{
    [Fact]
    public void GetScaleFactor_WithZeroHandle_ReturnsDefaultScale()
    {
        var scale = WindowDpiHelper.GetScaleFactor(nint.Zero);

        Assert.Equal(1.0, scale);
    }

    [Fact]
    public void GetScaleFactor_WithInvalidHandle_ReturnsDefaultScale()
    {
        var scale = WindowDpiHelper.GetScaleFactor(-1);

        Assert.Equal(1.0, scale);
    }
}

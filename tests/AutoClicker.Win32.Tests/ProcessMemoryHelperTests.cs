namespace AutoClicker.Win32.Tests;

public sealed class ProcessMemoryHelperTests
{
    [Fact]
    public void TrimWorkingSet_ForCurrentProcess_ReturnsTrue()
    {
        var result = ProcessMemoryHelper.TrimWorkingSet();

        Assert.True(result);
    }
}

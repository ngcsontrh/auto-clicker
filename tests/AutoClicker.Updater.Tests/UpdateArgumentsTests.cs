using AutoClicker.Updater;

namespace AutoClicker.Updater.Tests;

public sealed class UpdateArgumentsTests
{
    [Fact]
    public void TryParse_ValidArguments_Succeeds()
    {
        var args = new[]
        {
            "--pid", "1234",
            "--zip", @"C:\Temp\update.zip",
            "--target", @"C:\Apps\AutoClicker",
            "--exe", "AutoClicker.exe",
            "--cleanup", @"C:\Temp\staging"
        };

        var parsed = UpdateArguments.TryParse(args, out var result, out var error);

        Assert.True(parsed);
        Assert.Equal(string.Empty, error);
        Assert.NotNull(result);
        Assert.Equal(1234, result.ProcessId);
        Assert.Equal(@"C:\Temp\update.zip", result.PackagePath);
        Assert.Equal(@"C:\Apps\AutoClicker", result.TargetDirectory);
        Assert.Equal("AutoClicker.exe", result.ExecutableName);
        Assert.Equal(@"C:\Temp\staging", result.CleanupDirectory);
    }

    [Fact]
    public void BuildArgumentList_RoundTripsWithTryParse()
    {
        var original = new UpdateArguments(
            42,
            @"C:\Temp\pkg.zip",
            @"C:\Portable\AutoClicker",
            "AutoClicker.exe",
            @"C:\Temp\cleanup");

        var argList = UpdateArguments.BuildArgumentList(original).ToArray();
        var parsed = UpdateArguments.TryParse(argList, out var roundTripped, out var error);

        Assert.True(parsed);
        Assert.Equal(string.Empty, error);
        Assert.Equal(original, roundTripped);
    }

    [Theory]
    [InlineData(@"..\AutoClicker.exe")]
    [InlineData(@"sub\AutoClicker.exe")]
    [InlineData("sub/AutoClicker.exe")]
    public void TryParse_ExecutableWithDirectorySegments_Fails(string executableName)
    {
        var args = new[]
        {
            "--pid", "0",
            "--zip", @"C:\Temp\update.zip",
            "--target", @"C:\Apps\AutoClicker",
            "--exe", executableName
        };

        var parsed = UpdateArguments.TryParse(args, out var result, out var error);

        Assert.False(parsed);
        Assert.Null(result);
        Assert.NotEmpty(error);
    }

    [Fact]
    public void TryParse_NegativePid_Fails()
    {
        var args = new[]
        {
            "--pid", "-5",
            "--zip", @"C:\Temp\update.zip",
            "--target", @"C:\Apps\AutoClicker",
            "--exe", "AutoClicker.exe"
        };

        var parsed = UpdateArguments.TryParse(args, out var result, out var error);

        Assert.False(parsed);
        Assert.Null(result);
        Assert.NotEmpty(error);
    }

    [Fact]
    public void TryParse_MissingRequiredOption_Fails()
    {
        var args = new[]
        {
            "--pid", "10",
            "--target", @"C:\Apps\AutoClicker",
            "--exe", "AutoClicker.exe"
        };

        var parsed = UpdateArguments.TryParse(args, out var result, out var error);

        Assert.False(parsed);
        Assert.Null(result);
        Assert.Contains("--zip", error, StringComparison.Ordinal);
    }
}

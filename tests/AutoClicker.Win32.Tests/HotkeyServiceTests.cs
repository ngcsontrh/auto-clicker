namespace AutoClicker.Win32.Tests;

public sealed class HotkeyServiceTests
{
    [Fact]
    public void Constructor_InitializesDefaultState()
    {
        using var service = new HotkeyService();

        Assert.Equal("F6", service.Key);
        Assert.False(service.IsRegistered);
        Assert.False(service.IsListening);
    }

    [Theory]
    [InlineData("F1")]
    [InlineData("F2")]
    [InlineData("F3")]
    [InlineData("F4")]
    [InlineData("F5")]
    [InlineData("F6")]
    [InlineData("F7")]
    [InlineData("F8")]
    [InlineData("F9")]
    [InlineData("F10")]
    [InlineData("F11")]
    [InlineData("F12")]
    public void IsValidFunctionKey_ValidKeys_ReturnsTrue(string key)
    {
        Assert.True(HotkeyService.IsValidFunctionKey(key));
    }

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    [InlineData("F0")]
    [InlineData("F13")]
    [InlineData("f6")]
    [InlineData("A")]
    [InlineData(" F6 ")]
    [InlineData("Ctrl+F6")]
    public void IsValidFunctionKey_InvalidKeys_ReturnsFalse(string? key)
    {
        Assert.False(HotkeyService.IsValidFunctionKey(key));
    }

    [Theory]
    [InlineData("F1")]
    [InlineData("F6")]
    [InlineData("F12")]
    public void TrySetKey_BeforeInitialize_WithValidKey_UpdatesKey(string key)
    {
        using var service = new HotkeyService();

        var succeeded = service.TrySetKey(key, out var errorMessage);

        Assert.True(succeeded);
        Assert.Equal(string.Empty, errorMessage);
        Assert.Equal(key, service.Key);
        Assert.False(service.IsRegistered);
        Assert.False(service.IsListening);
    }

    [Theory]
    [InlineData("")]
    [InlineData("F0")]
    [InlineData("F13")]
    [InlineData("f6")]
    [InlineData("Enter")]
    public void TrySetKey_WithInvalidKey_ReturnsFalseAndPreservesKey(string invalidKey)
    {
        using var service = new HotkeyService();
        _ = service.TrySetKey("F8", out _);

        var succeeded = service.TrySetKey(invalidKey, out var errorMessage);

        Assert.False(succeeded);
        Assert.False(string.IsNullOrWhiteSpace(errorMessage));
        Assert.Equal("F8", service.Key);
    }

    [Fact]
    public void TryInitialize_WithZeroWindowHandle_ReturnsFalseAndDoesNotListen()
    {
        using var service = new HotkeyService();

        var succeeded = service.TryInitialize(nint.Zero, out var errorMessage);

        Assert.False(succeeded);
        Assert.False(string.IsNullOrWhiteSpace(errorMessage));
        Assert.False(service.IsListening);
        Assert.False(service.IsRegistered);
    }

    [Fact]
    public void Dispose_CalledMultipleTimes_DoesNotThrow()
    {
        var service = new HotkeyService();

        service.Dispose();
        service.Dispose();
    }

    [Fact]
    public void AfterDispose_TryInitializeAndTrySetKey_ThrowObjectDisposedException()
    {
        var service = new HotkeyService();
        service.Dispose();

        _ = Assert.Throws<ObjectDisposedException>(() => service.TryInitialize(nint.Zero, out _));
        _ = Assert.Throws<ObjectDisposedException>(() => service.TrySetKey("F7", out _));
    }

    [Fact]
    public void HotkeyPressed_SupportsStandardEventHandlerSubscription()
    {
        using var service = new HotkeyService();
        IHotkeyService hotkeyService = service;
        EventHandler handler = (_, _) => { };

        hotkeyService.HotkeyPressed += handler;
        hotkeyService.HotkeyPressed -= handler;
    }
}

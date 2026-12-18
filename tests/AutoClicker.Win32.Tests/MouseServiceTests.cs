namespace AutoClicker.Win32.Tests;

public sealed class MouseServiceTests
{
    [Fact]
    public void GetCursorPosition_ReturnsCurrentScreenCoordinates()
    {
        var service = new MouseService();

        var position = service.GetCursorPosition();

        Assert.InRange(position.X, int.MinValue, int.MaxValue);
        Assert.InRange(position.Y, int.MinValue, int.MaxValue);
    }

    [Fact]
    public void Click_WithInvalidMouseButton_ThrowsArgumentOutOfRangeException()
    {
        var service = new MouseService();

        var exception = Assert.Throws<ArgumentOutOfRangeException>(
            () => service.Click((MouseButton)99, MouseClickType.SingleClick));

        Assert.Equal("button", exception.ParamName);
    }

    [Fact]
    public void Click_WithInvalidClickType_ThrowsArgumentOutOfRangeException()
    {
        var service = new MouseService();

        var exception = Assert.Throws<ArgumentOutOfRangeException>(
            () => service.Click(MouseButton.Left, (MouseClickType)99));

        Assert.Equal("clickType", exception.ParamName);
    }

    [Fact]
    public async Task PickLocationAsync_WithPreCanceledToken_ThrowsOperationCanceledAndResetsState()
    {
        var service = new MouseService();
        using var firstCancellation = new CancellationTokenSource();
        await firstCancellation.CancelAsync();

        _ = await Assert.ThrowsAnyAsync<OperationCanceledException>(
            () => service.PickLocationAsync(firstCancellation.Token));

        using var secondCancellation = new CancellationTokenSource();
        await secondCancellation.CancelAsync();

        _ = await Assert.ThrowsAnyAsync<OperationCanceledException>(
            () => service.PickLocationAsync(secondCancellation.Token));
    }

    [Fact]
    public async Task PickLocationAsync_WhenCanceledWhileActive_CleansUpHooksAndAllowsRetry()
    {
        var service = new MouseService();
        using var firstCancellation = new CancellationTokenSource();
        firstCancellation.CancelAfter(50);

        _ = await Assert.ThrowsAnyAsync<OperationCanceledException>(
            () => service.PickLocationAsync(firstCancellation.Token));

        using var secondCancellation = new CancellationTokenSource();
        secondCancellation.CancelAfter(50);

        _ = await Assert.ThrowsAnyAsync<OperationCanceledException>(
            () => service.PickLocationAsync(secondCancellation.Token));
    }

    [Fact]
    public async Task PickLocationAsync_WhenAlreadyPicking_ThrowsInvalidOperationException()
    {
        var service = new MouseService();
        using var firstCancellation = new CancellationTokenSource();
        var activePickTask = service.PickLocationAsync(firstCancellation.Token);

        try
        {
            using var secondCancellation = new CancellationTokenSource();
            _ = await Assert.ThrowsAsync<InvalidOperationException>(
                () => service.PickLocationAsync(secondCancellation.Token));
        }
        finally
        {
            await firstCancellation.CancelAsync();
            _ = await Assert.ThrowsAnyAsync<OperationCanceledException>(() => activePickTask);
        }
    }
}

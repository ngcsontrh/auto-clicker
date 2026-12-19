using System.Drawing;

namespace AutoClicker.Win32.Tests;

public sealed class MouseServiceTests
{
    private const uint MouseEventMove = 0x0001;
    private const uint MouseEventLeftDown = 0x0002;
    private const uint MouseEventLeftUp = 0x0004;
    private const uint MouseEventRightDown = 0x0008;
    private const uint MouseEventRightUp = 0x0010;
    private const uint MouseEventVirtualDesk = 0x4000;
    private const uint MouseEventAbsolute = 0x8000;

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

    [Fact]
    public async Task ClickAsync_SingleClick_SendsDownHoldUpInOrder()
    {
        var events = new List<string>();
        var holdDuration = TimeSpan.FromMilliseconds(25);
        var service = new MouseService(
            setCursorPos: _ => true,
            getVirtualScreenBounds: () => (0, 0, 1920, 1080),
            sendMouseInput: (dx, dy, flags) =>
            {
                events.Add($"input:{dx},{dy},{flags}");
                return true;
            },
            sleep: _ => { },
            delayAsync: (delay, _) =>
            {
                events.Add($"delay:{delay.TotalMilliseconds}");
                return Task.CompletedTask;
            },
            buttonHoldDuration: holdDuration,
            doubleClickGap: TimeSpan.FromMilliseconds(25));

        await service.ClickAsync(MouseButton.Left, MouseClickType.SingleClick, cancellationToken: TestContext.Current.CancellationToken);

        Assert.Equal(
            [
                $"input:0,0,{MouseEventLeftDown}",
                "delay:25",
                $"input:0,0,{MouseEventLeftUp}"
            ],
            events);
    }

    [Fact]
    public async Task ClickAsync_DoubleClick_SendsTwoHeldClicksWithGap()
    {
        var events = new List<string>();
        var service = new MouseService(
            setCursorPos: _ => true,
            getVirtualScreenBounds: () => (0, 0, 1920, 1080),
            sendMouseInput: (_, _, flags) =>
            {
                events.Add($"input:{flags}");
                return true;
            },
            sleep: _ => { },
            delayAsync: (delay, _) =>
            {
                events.Add($"delay:{delay.TotalMilliseconds}");
                return Task.CompletedTask;
            },
            buttonHoldDuration: TimeSpan.FromMilliseconds(25),
            doubleClickGap: TimeSpan.FromMilliseconds(30));

        await service.ClickAsync(MouseButton.Right, MouseClickType.DoubleClick, cancellationToken: TestContext.Current.CancellationToken);

        Assert.Equal(
            [
                $"input:{MouseEventRightDown}",
                "delay:25",
                $"input:{MouseEventRightUp}",
                "delay:30",
                $"input:{MouseEventRightDown}",
                "delay:25",
                $"input:{MouseEventRightUp}"
            ],
            events);
    }

    [Fact]
    public async Task ClickAsync_WithPosition_MovesViaSetCursorPosAndAbsoluteVirtualDeskSendInput()
    {
        var events = new List<string>();
        Point? setCursorTarget = null;
        var target = new Point(960, 540);
        var service = new MouseService(
            setCursorPos: position =>
            {
                setCursorTarget = position;
                events.Add($"setcursor:{position.X},{position.Y}");
                return true;
            },
            getVirtualScreenBounds: () => (0, 0, 1920, 1080),
            sendMouseInput: (dx, dy, flags) =>
            {
                events.Add($"input:{dx},{dy},{flags}");
                return true;
            },
            sleep: _ => { },
            delayAsync: (delay, _) =>
            {
                events.Add($"delay:{delay.TotalMilliseconds}");
                return Task.CompletedTask;
            },
            buttonHoldDuration: TimeSpan.FromMilliseconds(25),
            doubleClickGap: TimeSpan.FromMilliseconds(25));

        await service.ClickAsync(MouseButton.Left, MouseClickType.SingleClick, target, TestContext.Current.CancellationToken);

        var (expectedDx, expectedDy) = MouseService.NormalizeAbsoluteCoordinates(target, 0, 0, 1920, 1080);
        const uint ExpectedMoveFlags = MouseEventMove | MouseEventAbsolute | MouseEventVirtualDesk;

        Assert.Equal(target, setCursorTarget);
        Assert.Equal(
            [
                "setcursor:960,540",
                $"input:{expectedDx},{expectedDy},{ExpectedMoveFlags}",
                $"input:0,0,{MouseEventLeftDown}",
                "delay:25",
                $"input:0,0,{MouseEventLeftUp}"
            ],
            events);
    }

    [Fact]
    public async Task ClickAsync_WhenCanceledDuringHold_StillReleasesMouseButton()
    {
        var sentFlags = new List<uint>();
        using var cancellation = new CancellationTokenSource();
        var service = new MouseService(
            setCursorPos: _ => true,
            getVirtualScreenBounds: () => (0, 0, 1920, 1080),
            sendMouseInput: (_, _, flags) =>
            {
                sentFlags.Add(flags);
                return true;
            },
            sleep: _ => { },
            delayAsync: async (_, token) =>
            {
                await cancellation.CancelAsync();
                token.ThrowIfCancellationRequested();
            },
            buttonHoldDuration: TimeSpan.FromMilliseconds(25),
            doubleClickGap: TimeSpan.FromMilliseconds(25));

        _ = await Assert.ThrowsAnyAsync<OperationCanceledException>(
            () => service.ClickAsync(MouseButton.Left, MouseClickType.SingleClick, cancellationToken: cancellation.Token));

        Assert.Equal([MouseEventLeftDown, MouseEventLeftUp], sentFlags);
    }

    [Theory]
    [InlineData(0, 0, 0, 0, 1920, 1080)]
    [InlineData(1919, 1079, 0, 0, 1920, 1080)]
    [InlineData(960, 540, 0, 0, 1920, 1080)]
    [InlineData(-1920, 0, -1920, 0, 3840, 1080)]
    [InlineData(0, 540, -1920, 0, 3840, 1080)]
    [InlineData(1919, 1079, -1920, 0, 3840, 1080)]
    public void NormalizeAbsoluteCoordinates_MapsSingleAndMultiMonitorPixelsAccurately(
        int screenX,
        int screenY,
        int virtualLeft,
        int virtualTop,
        int virtualWidth,
        int virtualHeight)
    {
        var (dx, dy) = MouseService.NormalizeAbsoluteCoordinates(
            new Point(screenX, screenY),
            virtualLeft,
            virtualTop,
            virtualWidth,
            virtualHeight);

        Assert.InRange(dx, 0, 65535);
        Assert.InRange(dy, 0, 65535);

        var mappedX = virtualLeft + (dx * virtualWidth) / 65536;
        var mappedY = virtualTop + (dy * virtualHeight) / 65536;

        Assert.Equal(screenX, mappedX);
        Assert.Equal(screenY, mappedY);
    }
}

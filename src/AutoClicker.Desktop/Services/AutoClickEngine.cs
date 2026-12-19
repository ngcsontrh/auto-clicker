using System.ComponentModel;
using System.Diagnostics;
using AutoClicker.Desktop.Models;
using AutoClicker.Win32;

namespace AutoClicker.Desktop.Services;

public sealed class AutoClickEngine : IAutoClickEngine
{
    private static readonly TimeSpan MinimumReleaseGap = TimeSpan.FromMilliseconds(20);

    private readonly IMouseService _mouseService;
    private readonly Lock _stateLock = new();

    private CancellationTokenSource? _cancellation;
    private bool _isRunning;
    private bool _disposed;

    public AutoClickEngine(IMouseService mouseService)
    {
        _mouseService = mouseService;
    }

    public bool IsRunning
    {
        get
        {
            lock (_stateLock)
            {
                return _isRunning;
            }
        }
    }

    public event EventHandler<bool>? RunningStateChanged;

    public event EventHandler<Exception>? Faulted;

    public void Start(ClickConfiguration configuration)
    {
        ArgumentNullException.ThrowIfNull(configuration);

        CancellationTokenSource cancellation;
        lock (_stateLock)
        {
            ObjectDisposedException.ThrowIf(_disposed, this);
            if (_isRunning)
            {
                return;
            }

            cancellation = new CancellationTokenSource();
            _cancellation = cancellation;
            _isRunning = true;
        }

        RunningStateChanged?.Invoke(this, true);
        _ = RunLoopAsync(configuration, cancellation);
    }

    public void RequestStop()
    {
        CancellationTokenSource? cancellation;
        lock (_stateLock)
        {
            cancellation = _cancellation;
        }

        if (cancellation is null)
        {
            return;
        }

        try
        {
            cancellation.Cancel();
        }
        catch (ObjectDisposedException)
        {
        }
    }

    public void Dispose()
    {
        CancellationTokenSource? cancellation;
        lock (_stateLock)
        {
            if (_disposed)
            {
                return;
            }

            _disposed = true;
            cancellation = _cancellation;
        }

        if (cancellation is null)
        {
            return;
        }

        try
        {
            cancellation.Cancel();
        }
        catch (ObjectDisposedException)
        {
        }
    }

    private async Task RunLoopAsync(ClickConfiguration configuration, CancellationTokenSource cancellation)
    {
        var token = cancellation.Token;
        Exception? faultedException = null;

        try
        {
            var repeatUntilStopped = configuration.RepeatUntilStopped;
            var repeatCount = configuration.RepeatCount;
            double completedClicks = 0;

            while (repeatUntilStopped || completedClicks < repeatCount)
            {
                token.ThrowIfCancellationRequested();

                var clickStartTimestamp = Stopwatch.GetTimestamp();
                await _mouseService.ClickAsync(
                    configuration.Button,
                    configuration.ClickType,
                    configuration.FixedPosition,
                    token).ConfigureAwait(false);
                completedClicks++;

                if (!repeatUntilStopped && completedClicks >= repeatCount)
                {
                    break;
                }

                var targetInterval = configuration.ComputeNextInterval();
                var elapsed = Stopwatch.GetElapsedTime(clickStartTimestamp);
                var remainingDelay = targetInterval - elapsed;
                var delay = remainingDelay > MinimumReleaseGap
                    ? remainingDelay
                    : MinimumReleaseGap;
                await Task.Delay(delay, token).ConfigureAwait(false);
            }
        }
        catch (OperationCanceledException) when (token.IsCancellationRequested)
        {
        }
        catch (Exception exception) when (
            exception is InvalidOperationException or Win32Exception or OverflowException)
        {
            faultedException = exception;
        }
        finally
        {
            lock (_stateLock)
            {
                if (ReferenceEquals(_cancellation, cancellation))
                {
                    _cancellation = null;
                }

                _isRunning = false;
            }

            cancellation.Dispose();

            if (faultedException is not null)
            {
                Faulted?.Invoke(this, faultedException);
            }

            RunningStateChanged?.Invoke(this, false);
        }
    }
}

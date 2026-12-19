using System.Drawing;
using AutoClicker.Win32;

namespace AutoClicker.Desktop.Models;

public sealed record ClickConfiguration
{
    public required TimeSpan BaseInterval { get; init; }

    public required bool IsRandomOffsetEnabled { get; init; }

    public required double RandomOffsetMilliseconds { get; init; }

    public required MouseButton Button { get; init; }

    public required MouseClickType ClickType { get; init; }

    public required bool RepeatUntilStopped { get; init; }

    public required double RepeatCount { get; init; }

    public required Point? FixedPosition { get; init; }

    public TimeSpan ComputeNextInterval(Random? random = null)
    {
        var intervalMilliseconds = BaseInterval.TotalMilliseconds;
        if (IsRandomOffsetEnabled)
        {
            var offset = ((random ?? Random.Shared).NextDouble() * 2 - 1) * RandomOffsetMilliseconds;
            intervalMilliseconds = Math.Max(0, intervalMilliseconds + offset);
        }

        return TimeSpan.FromMilliseconds(intervalMilliseconds);
    }
}

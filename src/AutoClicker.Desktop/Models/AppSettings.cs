using AutoClicker.Win32;

namespace AutoClicker.Desktop.Models;

public sealed class AppSettings
{
    public double IntervalHours { get; set; }
    public double IntervalMinutes { get; set; }
    public double IntervalSeconds { get; set; }
    public double IntervalMilliseconds { get; set; } = 100;
    public bool IsRandomOffsetEnabled { get; set; }
    public double RandomOffsetMilliseconds { get; set; } = 40;
    public int MouseButtonIndex { get; set; }
    public int ClickTypeIndex { get; set; }
    public double RepeatCount { get; set; } = 1;
    public bool RepeatUntilStopped { get; set; } = true;
    public bool UseCurrentLocation { get; set; } = true;
    public double CursorX { get; set; }
    public double CursorY { get; set; }
    public string HotkeyKey { get; set; } = "F6";
    public string ThemeMode { get; set; } = AppThemeModeMapper.SystemValue;
    public string Language { get; set; } = AppLanguageMapper.SystemValue;

    public bool IsValid =>
        double.IsFinite(IntervalHours) && IntervalHours >= 0 &&
        double.IsFinite(IntervalMinutes) && IntervalMinutes >= 0 &&
        double.IsFinite(IntervalSeconds) && IntervalSeconds >= 0 &&
        double.IsFinite(IntervalMilliseconds) && IntervalMilliseconds >= 0 &&
        double.IsFinite(RandomOffsetMilliseconds) && RandomOffsetMilliseconds >= 0 &&
        Enum.IsDefined((MouseButton)MouseButtonIndex) &&
        Enum.IsDefined((MouseClickType)ClickTypeIndex) &&
        double.IsFinite(RepeatCount) && RepeatCount >= 1 &&
        double.IsFinite(CursorX) && double.IsFinite(CursorY) &&
        HotkeyService.IsValidFunctionKey(HotkeyKey) &&
        AppThemeModeMapper.IsValid(ThemeMode) &&
        AppLanguageMapper.IsValid(Language);
}

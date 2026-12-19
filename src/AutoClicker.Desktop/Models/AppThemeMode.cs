using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;

namespace AutoClicker.Desktop.Models;

public enum AppThemeMode
{
    System = 0,
    Light = 1,
    Dark = 2
}

public static class AppThemeModeMapper
{
    public const string SystemValue = "System";
    public const string LightValue = "Light";
    public const string DarkValue = "Dark";

    public static string ToSettingValue(AppThemeMode mode) => mode switch
    {
        AppThemeMode.System => SystemValue,
        AppThemeMode.Light => LightValue,
        AppThemeMode.Dark => DarkValue,
        _ => throw new ArgumentOutOfRangeException(nameof(mode), mode, "Select a valid theme mode.")
    };

    public static bool TryParse(string? value, out AppThemeMode mode)
    {
        switch (value)
        {
            case SystemValue:
                mode = AppThemeMode.System;
                return true;
            case LightValue:
                mode = AppThemeMode.Light;
                return true;
            case DarkValue:
                mode = AppThemeMode.Dark;
                return true;
            default:
                mode = AppThemeMode.System;
                return false;
        }
    }

    public static AppThemeMode ParseOrDefault(string? value) =>
        TryParse(value, out var mode) ? mode : AppThemeMode.System;

    public static bool IsValid(string? value) =>
        TryParse(value, out _);

    public static ElementTheme ToElementTheme(AppThemeMode mode) => mode switch
    {
        AppThemeMode.Light => ElementTheme.Light,
        AppThemeMode.Dark => ElementTheme.Dark,
        _ => ElementTheme.Default
    };

    public static TitleBarTheme ToTitleBarTheme(AppThemeMode mode) => mode switch
    {
        AppThemeMode.Light => TitleBarTheme.Light,
        AppThemeMode.Dark => TitleBarTheme.Dark,
        _ => TitleBarTheme.UseDefaultAppMode
    };
}

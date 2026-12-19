using AutoClicker.Desktop.Models;

namespace AutoClicker.Desktop.Services;

public sealed class ThemeService : IThemeService
{
    private readonly IWindowService _windowService;

    public ThemeService(IWindowService windowService)
    {
        _windowService = windowService;
    }

    public AppThemeMode CurrentTheme { get; private set; } = AppThemeMode.System;

    public event EventHandler<AppThemeMode>? ThemeChanged;

    public void SetTheme(AppThemeMode themeMode)
    {
        if (!Enum.IsDefined(themeMode))
        {
            throw new ArgumentOutOfRangeException(nameof(themeMode), themeMode, "Select a valid theme mode.");
        }

        if (CurrentTheme == themeMode)
        {
            return;
        }

        CurrentTheme = themeMode;
        ApplyCurrentTheme();
        ThemeChanged?.Invoke(this, themeMode);
    }

    public void ApplyCurrentTheme()
    {
        _windowService.ApplyTheme(
            AppThemeModeMapper.ToElementTheme(CurrentTheme),
            AppThemeModeMapper.ToTitleBarTheme(CurrentTheme));
    }
}

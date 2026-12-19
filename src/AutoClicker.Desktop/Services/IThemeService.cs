using AutoClicker.Desktop.Models;

namespace AutoClicker.Desktop.Services;

public interface IThemeService
{
    AppThemeMode CurrentTheme { get; }

    event EventHandler<AppThemeMode>? ThemeChanged;

    void SetTheme(AppThemeMode themeMode);

    void ApplyCurrentTheme();
}

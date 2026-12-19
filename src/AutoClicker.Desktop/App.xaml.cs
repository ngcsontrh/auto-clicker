using AutoClicker.Desktop.Models;
using AutoClicker.Desktop.Services;
using AutoClicker.Desktop.ViewModels;
using AutoClicker.Desktop.Views;
using AutoClicker.Win32;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.UI.Xaml;

namespace AutoClicker.Desktop;

/// <summary>
/// Application composition root and startup coordinator.
/// </summary>
public partial class App : Application
{
    private ServiceProvider? _serviceProvider;
    private MainWindow? _mainWindow;

    public App()
    {
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        _serviceProvider = ConfigureServices();

        var settingsService = _serviceProvider.GetRequiredService<ISettingsService>();
        var localizationService = _serviceProvider.GetRequiredService<ILocalizationService>();
        var themeService = _serviceProvider.GetRequiredService<IThemeService>();
        var mainViewModel = _serviceProvider.GetRequiredService<MainPageViewModel>();

        _ = settingsService.TryLoad(out var settings, out var loadError);
        localizationService.SetLanguage(AppLanguageMapper.ParseOrDefault(settings.Language));
        themeService.SetTheme(AppThemeModeMapper.ParseOrDefault(settings.ThemeMode));
        mainViewModel.LoadFromSettings(settings, loadError);

        _mainWindow = _serviceProvider.GetRequiredService<MainWindow>();
        _mainWindow.Closed += HandleMainWindowClosed;
        _mainWindow.Activate();
    }

    private static ServiceProvider ConfigureServices()
    {
        var services = new ServiceCollection();

        services.AddSingleton<ILocalizationService, LocalizationService>();
        services.AddSingleton<ISettingsService, SettingsService>();
        services.AddSingleton<IMouseService, MouseService>();
        services.AddSingleton<IHotkeyService, HotkeyService>();
        services.AddSingleton<IAutoClickEngine>(
            provider => new AutoClickEngine(
                provider.GetRequiredService<IMouseService>()));
        services.AddSingleton<IWindowService>(
            provider => new WindowService(
                provider.GetRequiredService<ILocalizationService>()));
        services.AddSingleton<IThemeService>(
            provider => new ThemeService(
                provider.GetRequiredService<IWindowService>()));
        services.AddSingleton<IDialogService>(
            provider => new DialogService(
                provider.GetRequiredService<IWindowService>(),
                provider.GetRequiredService<ILocalizationService>()));
        services.AddSingleton<IUpdateService>(_ => new UpdateService());

        services.AddSingleton(
            provider => new MainPageViewModel(
                provider.GetRequiredService<IAutoClickEngine>(),
                provider.GetRequiredService<IHotkeyService>(),
                provider.GetRequiredService<IMouseService>(),
                provider.GetRequiredService<ISettingsService>(),
                provider.GetRequiredService<IThemeService>(),
                provider.GetRequiredService<ILocalizationService>(),
                provider.GetRequiredService<IDialogService>(),
                provider.GetRequiredService<IWindowService>(),
                provider.GetRequiredService<IUpdateService>()));

        services.AddSingleton(
            provider => new MainPage(
                provider.GetRequiredService<MainPageViewModel>()));

        services.AddSingleton(
            provider => new MainWindow(
                provider.GetRequiredService<MainPage>(),
                provider.GetRequiredService<IWindowService>(),
                provider.GetRequiredService<IThemeService>(),
                provider.GetRequiredService<ILocalizationService>()));

        return services.BuildServiceProvider();
    }

    private void HandleMainWindowClosed(object sender, WindowEventArgs args)
    {
        if (_mainWindow is not null)
        {
            _mainWindow.Closed -= HandleMainWindowClosed;
            _mainWindow = null;
        }

        _serviceProvider?.Dispose();
        _serviceProvider = null;
    }
}

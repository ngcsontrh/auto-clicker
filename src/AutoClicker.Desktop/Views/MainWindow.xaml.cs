using AutoClicker.Desktop.Models;
using AutoClicker.Desktop.Services;
using Microsoft.UI.Xaml;

namespace AutoClicker.Desktop.Views;

/// <summary>
/// The application window hosting the main view.
/// </summary>
public sealed partial class MainWindow : Window
{
    public MainWindow(
        MainPage mainPage,
        IWindowService windowService,
        IThemeService themeService,
        ILocalizationService localizationService)
    {
        Strings = localizationService.Strings;
        InitializeComponent();

        MainContentHost.Content = mainPage;
        windowService.Attach(this, WindowRoot, AppTitleBar);
        themeService.ApplyCurrentTheme();
    }

    public LocalizedStrings Strings { get; }
}

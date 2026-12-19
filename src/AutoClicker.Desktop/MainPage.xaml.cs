using System.Globalization;
using AutoClicker.Desktop.ViewModels;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.Windows.ApplicationModel.Resources;

namespace AutoClicker.Desktop;

/// <summary>
/// The main content page displayed inside the application window.
/// </summary>
public sealed partial class MainPage : UserControl
{
    private ResourceLoader? _resourceLoader;

    public MainPage()
    {
        ViewModel = App.Services.GetRequiredService<MainPageViewModel>();
        InitializeComponent();
        Loaded += MainPage_Loaded;
        Unloaded += MainPage_Unloaded;
    }

    public MainPageViewModel ViewModel { get; }

    public static Style GetStartButtonStyle(bool isRunning)
    {
        var key = isRunning ? "StopButtonStyle" : "AccentButtonStyle";
        return (Style)Application.Current.Resources[key];
    }

    private void MainPage_Loaded(object sender, RoutedEventArgs e)
    {
        ViewModel.InitializeHotkey(App.WindowHandle);
        _ = StartButton.Focus(FocusState.Programmatic);
    }

    private void MainPage_Unloaded(object sender, RoutedEventArgs e)
    {
        Loaded -= MainPage_Loaded;
        Unloaded -= MainPage_Unloaded;
        ViewModel.Dispose();
    }

    private async void HotkeySettingButton_Click()
    {
        var selectedIndex = int.TryParse(
            ViewModel.HotkeyKey.AsSpan(1),
            NumberStyles.Integer,
            CultureInfo.InvariantCulture,
            out var keyNumber)
            ? keyNumber - 1
            : 5;

        var hotkeyPicker = new ComboBox
        {
            MinWidth = 160,
            SelectedIndex = selectedIndex
        };
        AutomationProperties.SetAutomationId(hotkeyPicker, "HotkeyPickerComboBox");
        AutomationProperties.SetName(
            hotkeyPicker,
            GetResourceString("HotkeyPickerAccessibleName", "Start/Stop hotkey"));

        for (var functionKey = 1; functionKey <= 12; functionKey++)
        {
            hotkeyPicker.Items.Add($"F{functionKey}");
        }

        var dialog = new ContentDialog
        {
            Title = GetResourceString("HotkeyDialogTitle", "Start/Stop hotkey"),
            Content = hotkeyPicker,
            PrimaryButtonText = GetResourceString("HotkeyDialogPrimaryButton", "Save"),
            CloseButtonText = GetResourceString("HotkeyDialogCloseButton", "Cancel"),
            DefaultButton = ContentDialogButton.Primary,
            XamlRoot = XamlRoot
        };

        if (await dialog.ShowAsync() == ContentDialogResult.Primary &&
            hotkeyPicker.SelectedIndex >= 0)
        {
            var selectedKey = $"F{hotkeyPicker.SelectedIndex + 1}";
            ViewModel.SetHotkey(selectedKey);
        }
    }

    private string GetResourceString(string key, string fallback)
    {
        _resourceLoader ??= new ResourceLoader();
        var value = _resourceLoader.GetString(key);
        return string.IsNullOrEmpty(value) ? fallback : value;
    }
}

using System.Globalization;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace AutoClicker.Desktop.Services;

public sealed class DialogService : IDialogService
{
    private const int DefaultHotkeyIndex = 5;
    private const int FirstFunctionKey = 1;
    private const int LastFunctionKey = 12;

    private readonly IWindowService _windowService;
    private readonly ILocalizationService _localizationService;
    private bool _isDialogOpen;

    public DialogService(IWindowService windowService, ILocalizationService localizationService)
    {
        _windowService = windowService;
        _localizationService = localizationService;
    }

    public async Task<string?> PickHotkeyAsync(string currentHotkeyKey)
    {
        if (_isDialogOpen || _windowService.XamlRoot is not { } xamlRoot)
        {
            return null;
        }

        var strings = _localizationService.Strings;
        var selectedIndex = currentHotkeyKey.Length > 1 &&
            int.TryParse(
                currentHotkeyKey.AsSpan(1),
                NumberStyles.Integer,
                CultureInfo.InvariantCulture,
                out var keyNumber) &&
            keyNumber is >= FirstFunctionKey and <= LastFunctionKey
                ? keyNumber - 1
                : DefaultHotkeyIndex;

        var hotkeyPicker = new ComboBox
        {
            MinWidth = 160,
            SelectedIndex = selectedIndex
        };
        AutomationProperties.SetAutomationId(hotkeyPicker, "HotkeyPickerComboBox");
        AutomationProperties.SetName(hotkeyPicker, strings.HotkeyPickerAccessibleName);

        for (var functionKey = FirstFunctionKey; functionKey <= LastFunctionKey; functionKey++)
        {
            hotkeyPicker.Items.Add($"F{functionKey}");
        }

        var dialog = new ContentDialog
        {
            Title = strings.HotkeyDialogTitle,
            Content = hotkeyPicker,
            PrimaryButtonText = strings.HotkeyDialogPrimaryButton,
            CloseButtonText = strings.HotkeyDialogCloseButton,
            DefaultButton = ContentDialogButton.Primary,
            XamlRoot = xamlRoot
        };

        _isDialogOpen = true;
        try
        {
            var result = await dialog.ShowAsync();
            return result == ContentDialogResult.Primary && hotkeyPicker.SelectedIndex >= 0
                ? $"F{hotkeyPicker.SelectedIndex + 1}"
                : null;
        }
        finally
        {
            _isDialogOpen = false;
        }
    }
}

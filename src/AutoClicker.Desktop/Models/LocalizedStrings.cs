using System.Globalization;
using CommunityToolkit.Mvvm.ComponentModel;

namespace AutoClicker.Desktop.Models;

public sealed partial class LocalizedStrings : ObservableObject
{
    private readonly Func<string, string, string> _getString;

    public LocalizedStrings(Func<string, string, string> getString)
    {
        _getString = getString;
    }

    public string AppTitle => _getString("AppTitle", "Auto Clicker");

    public string ClickIntervalHeader => _getString("ClickIntervalHeader", "Click interval");

    public string ClickOptionsHeader => _getString("ClickOptionsHeader", "Click options");

    public string ClickRepeatHeader => _getString("ClickRepeatHeader", "Click repeat");

    public string CursorPositionHeader => _getString("CursorPositionHeader", "Cursor position");

    public string SettingsHeader => _getString("SettingsHeader", "Settings");

    public string HoursLabel => _getString("HoursLabel", "Hours");

    public string HoursAccessibleName => _getString("HoursAccessibleName", "Hours");

    public string MinutesLabel => _getString("MinutesLabel", "Mins");

    public string MinutesAccessibleName => _getString("MinutesAccessibleName", "Minutes");

    public string SecondsLabel => _getString("SecondsLabel", "Secs");

    public string SecondsAccessibleName => _getString("SecondsAccessibleName", "Seconds");

    public string MillisecondsLabel => _getString("MillisecondsLabel", "Milliseconds");

    public string MillisecondsAccessibleName => _getString("MillisecondsAccessibleName", "Milliseconds");

    public string RandomOffsetCheckBox => _getString("RandomOffsetCheckBox", "Random offset");

    public string RandomOffsetAccessibleName => _getString("RandomOffsetAccessibleName", "Random offset milliseconds");

    public string RandomOffsetMillisecondsLabel => _getString("RandomOffsetMillisecondsLabel", "Milliseconds");

    public string MouseButtonLabel => _getString("MouseButtonLabel", "Mouse button:");

    public string MouseButtonAccessibleName => _getString("MouseButtonAccessibleName", "Mouse button");

    public string MouseButtonLeftItem => _getString("MouseButtonLeftItem", "Left");

    public string MouseButtonRightItem => _getString("MouseButtonRightItem", "Right");

    public string MouseButtonMiddleItem => _getString("MouseButtonMiddleItem", "Middle");

    public string ClickTypeLabel => _getString("ClickTypeLabel", "Click type:");

    public string ClickTypeAccessibleName => _getString("ClickTypeAccessibleName", "Click type");

    public string ClickTypeSingleItem => _getString("ClickTypeSingleItem", "Single");

    public string ClickTypeDoubleItem => _getString("ClickTypeDoubleItem", "Double");

    public string RepeatFixedRadioButton => _getString("RepeatFixedRadioButton", "Repeat");

    public string RepeatCountAccessibleName => _getString("RepeatCountAccessibleName", "Repeat count");

    public string RepeatTimesLabel => _getString("RepeatTimesLabel", "times");

    public string RepeatUntilStoppedRadioButton => _getString("RepeatUntilStoppedRadioButton", "Repeat until stopped");

    public string CurrentPositionRadioButton => _getString("CurrentPositionRadioButton", "Current position");

    public string PickLocationRadioButton => _getString("PickLocationRadioButton", "Pick location");

    public string PickLocationToolTip => _getString(
        "PickLocationToolTip",
        "Move the pointer to the desired screen location and click. Press Esc to cancel.");

    public string PickLocationAccessibleName => _getString("PickLocationAccessibleName", "Pick screen location");

    public string CursorXLabel => _getString("CursorXLabel", "X");

    public string CursorXAccessibleName => _getString("CursorXAccessibleName", "Cursor X coordinate");

    public string CursorYLabel => _getString("CursorYLabel", "Y");

    public string CursorYAccessibleName => _getString("CursorYAccessibleName", "Cursor Y coordinate");

    public string HotkeySettingLabel => _getString("HotkeySettingLabel", "Hotkey setting:");

    public string HotkeySettingAccessibleName => _getString("HotkeySettingAccessibleName", "Hotkey setting");

    public string ThemeLabel => _getString("ThemeLabel", "Theme:");

    public string ThemeModeAccessibleName => _getString("ThemeModeAccessibleName", "Theme");

    public string ThemeSystemItem => _getString("ThemeSystemItem", "System");

    public string ThemeLightItem => _getString("ThemeLightItem", "Light");

    public string ThemeDarkItem => _getString("ThemeDarkItem", "Dark");

    public string LanguageLabel => _getString("LanguageLabel", "Language:");

    public string LanguageAccessibleName => _getString("LanguageAccessibleName", "Language");

    public string LanguageSystemItem => _getString("LanguageSystemItem", "System");

    public string UpdatesLabel => _getString("UpdatesLabel", "Updates:");

    public string CheckUpdatesButton => _getString("CheckUpdatesButton", "Check for updates");

    public string CheckingUpdatesButton => _getString("CheckingUpdatesButton", "Checking...");

    public string CheckUpdatesAccessibleName => _getString("CheckUpdatesAccessibleName", "Check for updates");

    public string UpdateNowButton => _getString("UpdateNowButton", "Update now");

    public string CancelUpdateButton => _getString("CancelUpdateButton", "Cancel");

    public string UpdateTitleAvailable => _getString("UpdateTitleAvailable", "Update available");

    public string UpdateTitleUpToDate => _getString("UpdateTitleUpToDate", "You're up to date");

    public string UpdateTitleDownloading => _getString("UpdateTitleDownloading", "Downloading update");

    public string UpdateTitleError => _getString("UpdateTitleError", "Update failed");

    public string FormatUpdateAvailableMessage(string version) =>
        Format("UpdateAvailableMessageFormat", "Version {0} is available to download and install.", version);

    public string FormatUpdateUpToDateMessage(string version) =>
        Format("UpdateUpToDateMessageFormat", "Auto Clicker {0} is the latest version.", version);

    public string FormatUpdateDownloadingMessage(string version) =>
        Format("UpdateDownloadingMessageFormat", "Downloading version {0}...", version);

    public string FormatUpdateErrorMessage(string detail) =>
        Format("UpdateErrorMessageFormat", "Could not complete update: {0}", detail);

    public string HotkeyDialogTitle => _getString("HotkeyDialogTitle", "Start/Stop hotkey");

    public string HotkeyDialogPrimaryButton => _getString("HotkeyDialogPrimaryButton", "Save");

    public string HotkeyDialogCloseButton => _getString("HotkeyDialogCloseButton", "Cancel");

    public string HotkeyPickerAccessibleName => _getString("HotkeyPickerAccessibleName", "Start/Stop hotkey");

    public string ErrorTitleAutoClick => _getString("ErrorTitleAutoClick", "Auto-click stopped");

    public string ErrorTitleLocationPick => _getString("ErrorTitleLocationPick", "Location picker unavailable");

    public string ErrorTitleSettings => _getString("ErrorTitleSettings", "Settings unavailable");

    public string ErrorTitleHotkey => _getString("ErrorTitleHotkey", "Global hotkey unavailable");

    public string ErrorInvalidMouseButton => _getString("ErrorInvalidMouseButton", "Select a valid mouse button.");

    public string ErrorInvalidClickType => _getString("ErrorInvalidClickType", "Select a valid click type.");

    public string ErrorInvalidRepeatCount => _getString("ErrorInvalidRepeatCount", "Repeat count must be at least 1.");

    public string ErrorInvalidInterval => _getString(
        "ErrorInvalidInterval",
        "Click interval must be a non-negative, finite value.");

    public string ErrorInvalidRandomOffset => _getString(
        "ErrorInvalidRandomOffset",
        "Random offset must be a non-negative, finite value.");

    public string FormatStartButton(string hotkeyKey) =>
        Format("StartButtonFormat", "Start ({0})", hotkeyKey);

    public string FormatStopButton(string hotkeyKey) =>
        Format("StopButtonFormat", "Stop ({0})", hotkeyKey);

    public string FormatLoadSettingsError(string detail) =>
        Format("ErrorLoadSettingsFormat", "Could not load settings: {0}", detail);

    public string FormatLoadHotkeyError(string detail) =>
        Format("ErrorLoadHotkeyFormat", "Could not load the saved hotkey: {0}", detail);

    public string FormatSaveSettingsError(string detail) =>
        Format("ErrorSaveSettingsFormat", "Could not save settings: {0}", detail);

    public string FormatAutoClickStoppedError(string detail) =>
        Format("ErrorAutoClickStoppedFormat", "Auto-click stopped: {0}", detail);

    internal void Refresh() => OnPropertyChanged(string.Empty);

    private string Format(string key, string fallback, string argument) =>
        string.Format(CultureInfo.CurrentCulture, _getString(key, fallback), argument);
}

using System.ComponentModel;
using System.Drawing;
using AutoClicker.Desktop.Models;
using AutoClicker.Desktop.Services;
using AutoClicker.Win32;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;

namespace AutoClicker.Desktop.ViewModels;

public sealed partial class MainPageViewModel : ObservableObject, IDisposable
{
    private readonly IAutoClickEngine _autoClickEngine;
    private readonly IHotkeyService _hotkeyService;
    private readonly IMouseService _mouseService;
    private readonly ISettingsService _settingsService;
    private readonly IThemeService _themeService;
    private readonly ILocalizationService _localizationService;
    private readonly IDialogService _dialogService;
    private readonly IWindowService _windowService;

    private CancellationTokenSource? _locationPickCancellation;
    private bool _isHydratingSettings;
    private bool _disposed;

    public MainPageViewModel(
        IAutoClickEngine autoClickEngine,
        IHotkeyService hotkeyService,
        IMouseService mouseService,
        ISettingsService settingsService,
        IThemeService themeService,
        ILocalizationService localizationService,
        IDialogService dialogService,
        IWindowService windowService)
    {
        _autoClickEngine = autoClickEngine;
        _hotkeyService = hotkeyService;
        _mouseService = mouseService;
        _settingsService = settingsService;
        _themeService = themeService;
        _localizationService = localizationService;
        _dialogService = dialogService;
        _windowService = windowService;

        _hotkeyService.HotkeyPressed += HandleHotkeyPressed;
        _localizationService.LanguageChanged += HandleLanguageChanged;
        _autoClickEngine.RunningStateChanged += HandleRunningStateChanged;
        _autoClickEngine.Faulted += HandleAutoClickFaulted;
    }

    public LocalizedStrings Strings => _localizationService.Strings;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(StartStopText))]
    [NotifyPropertyChangedFor(nameof(CanPickLocation))]
    [NotifyCanExecuteChangedFor(nameof(PickLocationCommand))]
    public partial bool IsRunning { get; private set; }

    [ObservableProperty]
    public partial double IntervalHours { get; set; }

    [ObservableProperty]
    public partial double IntervalMinutes { get; set; }

    [ObservableProperty]
    public partial double IntervalSeconds { get; set; }

    [ObservableProperty]
    public partial double IntervalMilliseconds { get; set; } = 100;

    [ObservableProperty]
    public partial bool IsRandomOffsetEnabled { get; set; }

    [ObservableProperty]
    public partial double RandomOffsetMilliseconds { get; set; } = 40;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(MouseButtonIndex))]
    public partial MouseButton SelectedMouseButton { get; set; } = MouseButton.Left;

    public int MouseButtonIndex
    {
        get => (int)SelectedMouseButton;
        set
        {
            if (Enum.IsDefined((MouseButton)value))
            {
                SelectedMouseButton = (MouseButton)value;
            }
        }
    }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ClickTypeIndex))]
    public partial MouseClickType SelectedClickType { get; set; } = MouseClickType.SingleClick;

    public int ClickTypeIndex
    {
        get => (int)SelectedClickType;
        set
        {
            if (Enum.IsDefined((MouseClickType)value))
            {
                SelectedClickType = (MouseClickType)value;
            }
        }
    }

    [ObservableProperty]
    public partial double RepeatCount { get; set; } = 1;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsFixedRepeat))]
    public partial bool RepeatUntilStopped { get; set; } = true;

    public bool IsFixedRepeat
    {
        get => !RepeatUntilStopped;
        set
        {
            if (value)
            {
                RepeatUntilStopped = false;
            }
        }
    }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(UseSelectedLocation))]
    public partial bool UseCurrentLocation { get; set; } = true;

    public bool UseSelectedLocation
    {
        get => !UseCurrentLocation;
        set
        {
            if (value)
            {
                UseCurrentLocation = false;
            }
        }
    }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CanPickLocation))]
    [NotifyCanExecuteChangedFor(nameof(PickLocationCommand))]
    public partial bool IsPickingLocation { get; set; }

    public bool CanPickLocation => !IsRunning && !IsPickingLocation;

    [ObservableProperty]
    public partial double CursorX { get; set; }

    [ObservableProperty]
    public partial double CursorY { get; set; }

    [ObservableProperty]
    public partial bool IsErrorOpen { get; set; }

    [ObservableProperty]
    public partial string ErrorTitle { get; set; } = string.Empty;

    [ObservableProperty]
    public partial string ErrorMessage { get; set; } = string.Empty;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(StartStopText))]
    public partial string HotkeyKey { get; set; } = "F6";

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ThemeModeIndex))]
    public partial AppThemeMode SelectedTheme { get; set; } = AppThemeMode.System;

    public int ThemeModeIndex
    {
        get => (int)SelectedTheme;
        set
        {
            if (Enum.IsDefined((AppThemeMode)value))
            {
                SelectedTheme = (AppThemeMode)value;
            }
        }
    }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(LanguageIndex))]
    public partial AppLanguage SelectedLanguage { get; set; } = AppLanguage.System;

    public int LanguageIndex
    {
        get => (int)SelectedLanguage;
        set
        {
            if (Enum.IsDefined((AppLanguage)value))
            {
                SelectedLanguage = (AppLanguage)value;
            }
        }
    }

    public string StartStopText => IsRunning
        ? Strings.FormatStopButton(HotkeyKey)
        : Strings.FormatStartButton(HotkeyKey);

    public void LoadFromSettings(AppSettings settings, string? loadErrorMessage = null)
    {
        ArgumentNullException.ThrowIfNull(settings);

        _isHydratingSettings = true;
        try
        {
            IntervalHours = settings.IntervalHours;
            IntervalMinutes = settings.IntervalMinutes;
            IntervalSeconds = settings.IntervalSeconds;
            IntervalMilliseconds = settings.IntervalMilliseconds;
            IsRandomOffsetEnabled = settings.IsRandomOffsetEnabled;
            RandomOffsetMilliseconds = settings.RandomOffsetMilliseconds;
            SelectedMouseButton = Enum.IsDefined((MouseButton)settings.MouseButtonIndex)
                ? (MouseButton)settings.MouseButtonIndex
                : MouseButton.Left;
            SelectedClickType = Enum.IsDefined((MouseClickType)settings.ClickTypeIndex)
                ? (MouseClickType)settings.ClickTypeIndex
                : MouseClickType.SingleClick;
            RepeatCount = settings.RepeatCount;
            RepeatUntilStopped = settings.RepeatUntilStopped;
            UseCurrentLocation = settings.UseCurrentLocation;
            CursorX = settings.CursorX;
            CursorY = settings.CursorY;
            SelectedTheme = AppThemeModeMapper.ParseOrDefault(settings.ThemeMode);
            SelectedLanguage = AppLanguageMapper.ParseOrDefault(settings.Language);

            if (loadErrorMessage is not null)
            {
                ShowError(
                    Strings.ErrorTitleSettings,
                    Strings.FormatLoadSettingsError(loadErrorMessage));
            }
            else if (!_hotkeyService.TrySetKey(settings.HotkeyKey, out var hotkeyError))
            {
                ShowError(
                    Strings.ErrorTitleSettings,
                    Strings.FormatLoadHotkeyError(hotkeyError));
            }
            else
            {
                HotkeyKey = settings.HotkeyKey;
            }
        }
        finally
        {
            _isHydratingSettings = false;
        }
    }

    public void Initialize()
    {
        if (!_hotkeyService.TryInitialize(_windowService.WindowHandle, out var errorMessage))
        {
            ShowError(Strings.ErrorTitleHotkey, errorMessage);
        }
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;
        _hotkeyService.HotkeyPressed -= HandleHotkeyPressed;
        _localizationService.LanguageChanged -= HandleLanguageChanged;
        _autoClickEngine.RunningStateChanged -= HandleRunningStateChanged;
        _autoClickEngine.Faulted -= HandleAutoClickFaulted;

        _autoClickEngine.RequestStop();

        _locationPickCancellation?.Cancel();
        _locationPickCancellation?.Dispose();
        _locationPickCancellation = null;
    }

    [RelayCommand]
    private void ToggleRunning()
    {
        if (_autoClickEngine.IsRunning)
        {
            _autoClickEngine.RequestStop();
            return;
        }

        _locationPickCancellation?.Cancel();
        ClearError();

        if (!TryBuildClickConfiguration(out var configuration, out var validationError))
        {
            ShowError(
                Strings.ErrorTitleAutoClick,
                Strings.FormatAutoClickStoppedError(validationError));
            return;
        }

        _autoClickEngine.Start(configuration);
    }

    [RelayCommand(CanExecute = nameof(CanPickLocation))]
    private async Task PickLocationAsync()
    {
        if (!CanPickLocation)
        {
            return;
        }

        var cancellation = new CancellationTokenSource();
        _locationPickCancellation = cancellation;
        IsPickingLocation = true;
        ClearError();

        try
        {
            var location = await _mouseService.PickLocationAsync(cancellation.Token);
            CursorX = location.X;
            CursorY = location.Y;
            UseCurrentLocation = false;
        }
        catch (OperationCanceledException) when (cancellation.IsCancellationRequested)
        {
        }
        catch (OperationCanceledException)
        {
            // Escape cancels location selection without altering saved coordinates.
        }
        catch (Exception exception) when (exception is InvalidOperationException or Win32Exception)
        {
            ShowError(Strings.ErrorTitleLocationPick, exception.Message);
        }
        finally
        {
            if (ReferenceEquals(_locationPickCancellation, cancellation))
            {
                _locationPickCancellation = null;
            }

            IsPickingLocation = false;
            cancellation.Dispose();
        }
    }

    [RelayCommand]
    private async Task ConfigureHotkeyAsync()
    {
        var selectedKey = await _dialogService.PickHotkeyAsync(HotkeyKey);
        if (selectedKey is null)
        {
            return;
        }

        if (!_hotkeyService.TrySetKey(selectedKey, out var errorMessage))
        {
            ShowError(Strings.ErrorTitleHotkey, errorMessage);
            return;
        }

        HotkeyKey = selectedKey;
        ClearError();
    }

    private bool TryBuildClickConfiguration(out ClickConfiguration configuration, out string errorMessage)
    {
        configuration = null!;

        if (!Enum.IsDefined(SelectedMouseButton))
        {
            errorMessage = Strings.ErrorInvalidMouseButton;
            return false;
        }

        if (!Enum.IsDefined(SelectedClickType))
        {
            errorMessage = Strings.ErrorInvalidClickType;
            return false;
        }

        var repeatCount = Math.Ceiling(RepeatCount);
        if (!RepeatUntilStopped && (!double.IsFinite(repeatCount) || repeatCount < 1))
        {
            errorMessage = Strings.ErrorInvalidRepeatCount;
            return false;
        }

        var intervalMilliseconds =
            IntervalHours * 3_600_000 +
            IntervalMinutes * 60_000 +
            IntervalSeconds * 1_000 +
            IntervalMilliseconds;
        if (!double.IsFinite(intervalMilliseconds) || intervalMilliseconds < 0)
        {
            errorMessage = Strings.ErrorInvalidInterval;
            return false;
        }

        if (IsRandomOffsetEnabled && (!double.IsFinite(RandomOffsetMilliseconds) || RandomOffsetMilliseconds < 0))
        {
            errorMessage = Strings.ErrorInvalidRandomOffset;
            return false;
        }

        Point? fixedPosition = null;
        if (!UseCurrentLocation)
        {
            try
            {
                fixedPosition = new Point(Convert.ToInt32(CursorX), Convert.ToInt32(CursorY));
            }
            catch (OverflowException exception)
            {
                errorMessage = exception.Message;
                return false;
            }
        }

        configuration = new ClickConfiguration
        {
            BaseInterval = TimeSpan.FromMilliseconds(intervalMilliseconds),
            IsRandomOffsetEnabled = IsRandomOffsetEnabled,
            RandomOffsetMilliseconds = RandomOffsetMilliseconds,
            Button = SelectedMouseButton,
            ClickType = SelectedClickType,
            RepeatUntilStopped = RepeatUntilStopped,
            RepeatCount = repeatCount,
            FixedPosition = fixedPosition
        };
        errorMessage = string.Empty;
        return true;
    }

    private void PersistIfFinite(double value)
    {
        if (double.IsFinite(value))
        {
            PersistSettings();
        }
    }

    private void PersistSettings()
    {
        if (_isHydratingSettings)
        {
            return;
        }

        var settings = new AppSettings
        {
            IntervalHours = IntervalHours,
            IntervalMinutes = IntervalMinutes,
            IntervalSeconds = IntervalSeconds,
            IntervalMilliseconds = IntervalMilliseconds,
            IsRandomOffsetEnabled = IsRandomOffsetEnabled,
            RandomOffsetMilliseconds = RandomOffsetMilliseconds,
            MouseButtonIndex = (int)SelectedMouseButton,
            ClickTypeIndex = (int)SelectedClickType,
            RepeatCount = RepeatCount,
            RepeatUntilStopped = RepeatUntilStopped,
            UseCurrentLocation = UseCurrentLocation,
            CursorX = CursorX,
            CursorY = CursorY,
            HotkeyKey = HotkeyKey,
            ThemeMode = AppThemeModeMapper.ToSettingValue(SelectedTheme),
            Language = AppLanguageMapper.ToSettingValue(SelectedLanguage)
        };

        if (!settings.IsValid)
        {
            return;
        }

        try
        {
            _settingsService.Save(settings);
            ClearError();
        }
        catch (Exception exception) when (
            exception is IOException or UnauthorizedAccessException or InvalidDataException)
        {
            ShowError(
                Strings.ErrorTitleSettings,
                Strings.FormatSaveSettingsError(exception.Message));
        }
    }

    private void ShowError(string title, string message)
    {
        ErrorTitle = title;
        ErrorMessage = message;
        IsErrorOpen = true;
    }

    private void ClearError()
    {
        IsErrorOpen = false;
        ErrorTitle = string.Empty;
        ErrorMessage = string.Empty;
    }

    private void HandleHotkeyPressed(object? sender, EventArgs e)
    {
        _ = _windowService.RunOnUiThread(ToggleRunning);
    }

    private void HandleLanguageChanged(object? sender, AppLanguage language)
    {
        OnPropertyChanged(nameof(StartStopText));
    }

    private void HandleRunningStateChanged(object? sender, bool isRunning)
    {
        _ = _windowService.RunOnUiThread(() => IsRunning = isRunning);
    }

    private void HandleAutoClickFaulted(object? sender, Exception exception)
    {
        _ = _windowService.RunOnUiThread(() =>
            ShowError(
                Strings.ErrorTitleAutoClick,
                Strings.FormatAutoClickStoppedError(exception.Message)));
    }

    partial void OnIntervalHoursChanged(double value) => PersistIfFinite(value);

    partial void OnIntervalMinutesChanged(double value) => PersistIfFinite(value);

    partial void OnIntervalSecondsChanged(double value) => PersistIfFinite(value);

    partial void OnIntervalMillisecondsChanged(double value) => PersistIfFinite(value);

    partial void OnIsRandomOffsetEnabledChanged(bool value) => PersistSettings();

    partial void OnRandomOffsetMillisecondsChanged(double value) => PersistIfFinite(value);

    partial void OnSelectedMouseButtonChanged(MouseButton value) => PersistSettings();

    partial void OnSelectedClickTypeChanged(MouseClickType value) => PersistSettings();

    partial void OnRepeatCountChanged(double value) => PersistIfFinite(value);

    partial void OnRepeatUntilStoppedChanged(bool value) => PersistSettings();

    partial void OnUseCurrentLocationChanged(bool value) => PersistSettings();

    partial void OnCursorXChanged(double value) => PersistIfFinite(value);

    partial void OnCursorYChanged(double value) => PersistIfFinite(value);

    partial void OnHotkeyKeyChanged(string value) => PersistSettings();

    partial void OnSelectedThemeChanged(AppThemeMode value)
    {
        if (_isHydratingSettings)
        {
            return;
        }

        _themeService.SetTheme(value);
        PersistSettings();
    }

    partial void OnSelectedLanguageChanged(AppLanguage value)
    {
        if (_isHydratingSettings)
        {
            return;
        }

        _localizationService.SetLanguage(value);
        PersistSettings();
    }
}

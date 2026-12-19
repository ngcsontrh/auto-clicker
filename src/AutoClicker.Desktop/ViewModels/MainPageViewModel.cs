using System.ComponentModel;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.Text.Json;
using AutoClicker.Desktop.Services;
using AutoClicker.Win32;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Microsoft.Windows.ApplicationModel.Resources;

namespace AutoClicker.Desktop.ViewModels;

public sealed partial class MainPageViewModel : ObservableObject, IDisposable
{
    private static readonly TimeSpan MinimumReleaseGap = TimeSpan.FromMilliseconds(20);

    private readonly IHotkeyService _hotkeyService;
    private readonly IMouseService _mouseService;
    private readonly ISettingsService _settingsService;
    private readonly IThemeService _themeService;
    private readonly ResourceLoader _resourceLoader = new();

    private CancellationTokenSource? _clickCancellation;
    private CancellationTokenSource? _locationPickCancellation;
    private bool _isLoadingSettings;
    private bool _disposed;

    public MainPageViewModel(
        IHotkeyService hotkeyService,
        IMouseService mouseService,
        ISettingsService settingsService,
        IThemeService themeService)
    {
        _hotkeyService = hotkeyService;
        _mouseService = mouseService;
        _settingsService = settingsService;
        _themeService = themeService;
        _themeService.ThemeChanged += ThemeService_ThemeChanged;
        _hotkeyService.HotkeyPressed += ToggleRunning;
        LoadSettings();
    }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(StartStopText))]
    [NotifyPropertyChangedFor(nameof(CanPickLocation))]
    [NotifyCanExecuteChangedFor(nameof(PickLocationCommand))]
    public partial bool IsRunning { get; set; }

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
    public partial int MouseButtonIndex { get; set; }

    [ObservableProperty]
    public partial int ClickTypeIndex { get; set; }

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

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CanPickLocation))]
    [NotifyCanExecuteChangedFor(nameof(PickLocationCommand))]
    public partial bool IsPickingLocation { get; set; }

    public bool CanPickLocation => !IsRunning && !IsPickingLocation;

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
    public partial string ThemeMode { get; set; } = "System";

    public int ThemeModeIndex
    {
        get => ThemeMode switch
        {
            "System" => 0,
            "Light" => 1,
            "Dark" => 2,
            _ => -1
        };
        set => ThemeMode = value switch
        {
            0 => "System",
            1 => "Light",
            2 => "Dark",
            _ => throw new ArgumentOutOfRangeException(nameof(value), value, "Select a valid theme mode.")
        };
    }

    public string StartStopText => string.Format(
        CultureInfo.CurrentCulture,
        GetResourceString(IsRunning ? "StopButtonFormat" : "StartButtonFormat", IsRunning ? "Stop ({0})" : "Start ({0})"),
        HotkeyKey);

    public void InitializeHotkey(nint windowHandle)
    {
        if (!_hotkeyService.TryInitialize(windowHandle, out var errorMessage))
        {
            ShowError(
                GetResourceString("ErrorTitleHotkey", "Global hotkey unavailable"),
                errorMessage);
        }
    }

    public void SetHotkey(string key)
    {
        if (!_hotkeyService.TrySetKey(key, out var errorMessage))
        {
            ShowError(
                GetResourceString("ErrorTitleHotkey", "Global hotkey unavailable"),
                errorMessage);
            return;
        }

        HotkeyKey = key;
        ClearError();
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;
        _themeService.ThemeChanged -= ThemeService_ThemeChanged;
        _hotkeyService.HotkeyPressed -= ToggleRunning;

        _clickCancellation?.Cancel();
        _clickCancellation?.Dispose();
        _clickCancellation = null;

        _locationPickCancellation?.Cancel();
        _locationPickCancellation?.Dispose();
        _locationPickCancellation = null;
    }

    [RelayCommand]
    private void ToggleRunning()
    {
        IsRunning = !IsRunning;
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
            // Escape cancels the location selection without changing the saved coordinates.
        }
        catch (Exception exception) when (exception is InvalidOperationException or Win32Exception)
        {
            ShowError(
                GetResourceString("ErrorTitleLocationPick", "Location picker unavailable"),
                exception.Message);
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

    private void ThemeService_ThemeChanged(object? sender, EventArgs e)
    {
        ThemeMode = _themeService.ThemeMode;
    }

    private void LoadSettings()
    {
        AppSettings settings;
        try
        {
            settings = _settingsService.Load();
        }
        catch (Exception exception) when (
            exception is IOException or UnauthorizedAccessException or
            JsonException or InvalidDataException)
        {
            ShowError(
                GetResourceString("ErrorTitleSettings", "Settings unavailable"),
                string.Format(
                    CultureInfo.CurrentCulture,
                    GetResourceString("ErrorLoadSettingsFormat", "Could not load settings: {0}"),
                    exception.Message));
            return;
        }

        _isLoadingSettings = true;
        try
        {
            IntervalHours = settings.IntervalHours;
            IntervalMinutes = settings.IntervalMinutes;
            IntervalSeconds = settings.IntervalSeconds;
            IntervalMilliseconds = settings.IntervalMilliseconds;
            IsRandomOffsetEnabled = settings.IsRandomOffsetEnabled;
            RandomOffsetMilliseconds = settings.RandomOffsetMilliseconds;
            MouseButtonIndex = settings.MouseButtonIndex;
            ClickTypeIndex = settings.ClickTypeIndex;
            RepeatCount = settings.RepeatCount;
            RepeatUntilStopped = settings.RepeatUntilStopped;
            UseCurrentLocation = settings.UseCurrentLocation;
            CursorX = settings.CursorX;
            CursorY = settings.CursorY;
            ThemeMode = settings.ThemeMode;

            if (!_hotkeyService.TrySetKey(settings.HotkeyKey, out var errorMessage))
            {
                ShowError(
                    GetResourceString("ErrorTitleSettings", "Settings unavailable"),
                    string.Format(
                        CultureInfo.CurrentCulture,
                        GetResourceString("ErrorLoadHotkeyFormat", "Could not load the saved hotkey: {0}"),
                        errorMessage));
            }
            else
            {
                HotkeyKey = settings.HotkeyKey;
            }
        }
        finally
        {
            _isLoadingSettings = false;
        }
    }

    private void SaveSettings()
    {
        if (_isLoadingSettings)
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
            MouseButtonIndex = MouseButtonIndex,
            ClickTypeIndex = ClickTypeIndex,
            RepeatCount = RepeatCount,
            RepeatUntilStopped = RepeatUntilStopped,
            UseCurrentLocation = UseCurrentLocation,
            CursorX = CursorX,
            CursorY = CursorY,
            HotkeyKey = HotkeyKey,
            ThemeMode = ThemeMode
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
                GetResourceString("ErrorTitleSettings", "Settings unavailable"),
                string.Format(
                    CultureInfo.CurrentCulture,
                    GetResourceString("ErrorSaveSettingsFormat", "Could not save settings: {0}"),
                    exception.Message));
        }
    }

    partial void OnIntervalHoursChanged(double value)
    {
        if (double.IsFinite(value))
        {
            SaveSettings();
        }
    }

    partial void OnIntervalMinutesChanged(double value)
    {
        if (double.IsFinite(value))
        {
            SaveSettings();
        }
    }

    partial void OnIntervalSecondsChanged(double value)
    {
        if (double.IsFinite(value))
        {
            SaveSettings();
        }
    }

    partial void OnIntervalMillisecondsChanged(double value)
    {
        if (double.IsFinite(value))
        {
            SaveSettings();
        }
    }

    partial void OnIsRandomOffsetEnabledChanged(bool value) => SaveSettings();

    partial void OnRandomOffsetMillisecondsChanged(double value)
    {
        if (double.IsFinite(value))
        {
            SaveSettings();
        }
    }

    partial void OnMouseButtonIndexChanged(int value) => SaveSettings();

    partial void OnClickTypeIndexChanged(int value) => SaveSettings();

    partial void OnRepeatCountChanged(double value)
    {
        if (double.IsFinite(value))
        {
            SaveSettings();
        }
    }

    partial void OnRepeatUntilStoppedChanged(bool value) => SaveSettings();

    partial void OnUseCurrentLocationChanged(bool value) => SaveSettings();

    partial void OnCursorXChanged(double value)
    {
        if (double.IsFinite(value))
        {
            SaveSettings();
        }
    }

    partial void OnCursorYChanged(double value)
    {
        if (double.IsFinite(value))
        {
            SaveSettings();
        }
    }

    partial void OnHotkeyKeyChanged(string value) => SaveSettings();

    partial void OnThemeModeChanged(string value)
    {
        _themeService.SetThemeMode(value);
        SaveSettings();
    }

    partial void OnIsRunningChanged(bool value)
    {
        if (value)
        {
            _locationPickCancellation?.Cancel();
            ClearError();
            var cancellation = new CancellationTokenSource();
            _clickCancellation = cancellation;
            _ = RunAutoClickAsync(cancellation);
        }
        else
        {
            _clickCancellation?.Cancel();
        }
    }

    private async Task RunAutoClickAsync(CancellationTokenSource cancellation)
    {
        var token = cancellation.Token;
        try
        {
            var button = MouseButtonIndex switch
            {
                0 => MouseButton.Left,
                1 => MouseButton.Right,
                2 => MouseButton.Middle,
                _ => throw new InvalidOperationException(
                    GetResourceString("ErrorInvalidMouseButton", "Select a valid mouse button."))
            };
            var clickType = ClickTypeIndex switch
            {
                0 => MouseClickType.SingleClick,
                1 => MouseClickType.DoubleClick,
                _ => throw new InvalidOperationException(
                    GetResourceString("ErrorInvalidClickType", "Select a valid click type."))
            };
            var repeatUntilStopped = RepeatUntilStopped;
            var repeatCount = Math.Ceiling(RepeatCount);
            if (!repeatUntilStopped && (!double.IsFinite(repeatCount) || repeatCount < 1))
            {
                throw new InvalidOperationException(
                    GetResourceString("ErrorInvalidRepeatCount", "Repeat count must be at least 1."));
            }

            double completedClicks = 0;
            while (repeatUntilStopped || completedClicks < repeatCount)
            {
                token.ThrowIfCancellationRequested();
                Point? position = UseCurrentLocation
                    ? null
                    : new Point(Convert.ToInt32(CursorX), Convert.ToInt32(CursorY));

                var clickStartTimestamp = Stopwatch.GetTimestamp();
                await _mouseService.ClickAsync(button, clickType, position, token);
                completedClicks++;

                if (!repeatUntilStopped && completedClicks >= repeatCount)
                {
                    break;
                }

                var targetInterval = GetClickInterval();
                var elapsed = Stopwatch.GetElapsedTime(clickStartTimestamp);
                var remainingDelay = targetInterval - elapsed;
                var delay = remainingDelay > MinimumReleaseGap
                    ? remainingDelay
                    : MinimumReleaseGap;
                await Task.Delay(delay, token);
            }

            if (!token.IsCancellationRequested)
            {
                IsRunning = false;
            }
        }
        catch (OperationCanceledException) when (token.IsCancellationRequested)
        {
        }
        catch (Exception exception) when (
            exception is InvalidOperationException or Win32Exception or OverflowException)
        {
            ShowError(
                GetResourceString("ErrorTitleAutoClick", "Auto-click stopped"),
                string.Format(
                    CultureInfo.CurrentCulture,
                    GetResourceString("ErrorAutoClickStoppedFormat", "Auto-click stopped: {0}"),
                    exception.Message));
            IsRunning = false;
        }
        finally
        {
            if (ReferenceEquals(_clickCancellation, cancellation))
            {
                _clickCancellation = null;
            }

            cancellation.Dispose();
        }
    }

    private TimeSpan GetClickInterval()
    {
        var intervalMilliseconds =
            IntervalHours * 3_600_000 +
            IntervalMinutes * 60_000 +
            IntervalSeconds * 1_000 +
            IntervalMilliseconds;

        if (!double.IsFinite(intervalMilliseconds) || intervalMilliseconds < 0)
        {
            throw new InvalidOperationException(
                GetResourceString("ErrorInvalidInterval", "Click interval must be a non-negative, finite value."));
        }

        if (IsRandomOffsetEnabled)
        {
            if (!double.IsFinite(RandomOffsetMilliseconds) || RandomOffsetMilliseconds < 0)
            {
                throw new InvalidOperationException(
                    GetResourceString("ErrorInvalidRandomOffset", "Random offset must be a non-negative, finite value."));
            }

            intervalMilliseconds = Math.Max(
                0,
                intervalMilliseconds + (Random.Shared.NextDouble() * 2 - 1) * RandomOffsetMilliseconds);
        }

        return TimeSpan.FromMilliseconds(intervalMilliseconds);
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

    private string GetResourceString(string key, string fallback)
    {
        var value = _resourceLoader.GetString(key);
        return string.IsNullOrEmpty(value) ? fallback : value;
    }
}

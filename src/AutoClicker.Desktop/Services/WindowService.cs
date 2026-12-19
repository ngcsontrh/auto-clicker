using AutoClicker.Desktop.Models;
using AutoClicker.Win32;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Graphics;
using WinRT.Interop;

namespace AutoClicker.Desktop.Services;

public sealed class WindowService : IWindowService
{
    private const double DefaultWidthDip = 740;
    private const double DefaultHeightDip = 670;
    private const int StartupTrimDelayMs = 500;

    private readonly ILocalizationService _localizationService;

    private Window? _window;
    private FrameworkElement? _rootElement;
    private DispatcherQueue? _dispatcherQueue;
    private DispatcherQueueTimer? _startupTrimTimer;
    private bool _hasTrimmedStartupMemory;
    private bool _disposed;

    public WindowService(ILocalizationService localizationService)
    {
        _localizationService = localizationService;
    }

    public nint WindowHandle { get; private set; }

    public XamlRoot? XamlRoot => _rootElement?.XamlRoot;

    public void Attach(Window window, FrameworkElement rootElement, TitleBar titleBar)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        ArgumentNullException.ThrowIfNull(window);
        ArgumentNullException.ThrowIfNull(rootElement);
        ArgumentNullException.ThrowIfNull(titleBar);

        DetachWindowEvents();

        _window = window;
        _rootElement = rootElement;
        _dispatcherQueue = window.DispatcherQueue;
        WindowHandle = WindowNative.GetWindowHandle(window);
        _hasTrimmedStartupMemory = false;

        _localizationService.LanguageChanged += HandleLanguageChanged;
        window.Activated += HandleWindowActivated;
        window.AppWindow.Changed += HandleAppWindowChanged;
        window.Closed += HandleWindowClosed;

        window.ExtendsContentIntoTitleBar = true;
        window.SetTitleBar(titleBar);
        if (AppWindowTitleBar.IsCustomizationSupported())
        {
            window.AppWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Standard;
        }

        var iconPath = Path.Combine(AppContext.BaseDirectory, "Assets", "AppIcon.ico");
        if (File.Exists(iconPath))
        {
            window.AppWindow.SetIcon(iconPath);
            window.AppWindow.SetTaskbarIcon(iconPath);
        }

        var scale = WindowDpiHelper.GetScaleFactor(WindowHandle);
        window.AppWindow.Resize(new SizeInt32(
            (int)Math.Ceiling(DefaultWidthDip * scale),
            (int)Math.Ceiling(DefaultHeightDip * scale)));

        CenterWindow(window.AppWindow);
        ApplyTitle();
    }

    public void ApplyTheme(ElementTheme elementTheme, TitleBarTheme titleBarTheme)
    {
        if (_rootElement is not null)
        {
            _rootElement.RequestedTheme = elementTheme;
        }

        if (_window is not null && AppWindowTitleBar.IsCustomizationSupported())
        {
            _window.AppWindow.TitleBar.PreferredTheme = titleBarTheme;
        }
    }

    public bool RunOnUiThread(Action action)
    {
        ArgumentNullException.ThrowIfNull(action);

        var dispatcherQueue = _dispatcherQueue;
        if (dispatcherQueue is null)
        {
            return false;
        }

        if (dispatcherQueue.HasThreadAccess)
        {
            action();
            return true;
        }

        return dispatcherQueue.TryEnqueue(() => action());
    }

    public void Close()
    {
        _window?.Close();
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;
        DetachWindowEvents();
    }

    private static void CenterWindow(AppWindow appWindow)
    {
        var displayArea = DisplayArea.GetFromWindowId(appWindow.Id, DisplayAreaFallback.Nearest);
        if (displayArea is null)
        {
            return;
        }

        var workArea = displayArea.WorkArea;
        var centeredPosition = new PointInt32(
            workArea.X + (workArea.Width - appWindow.Size.Width) / 2,
            workArea.Y + (workArea.Height - appWindow.Size.Height) / 2);
        appWindow.Move(centeredPosition);
    }

    private static void TrimProcessMemory()
    {
        GC.Collect(GC.MaxGeneration, GCCollectionMode.Aggressive, blocking: true, compacting: true);
        _ = ProcessMemoryHelper.TrimWorkingSet();
    }

    private void ApplyTitle()
    {
        if (_window is not null)
        {
            _window.Title = _localizationService.Strings.AppTitle;
        }
    }

    private void DetachWindowEvents()
    {
        if (_startupTrimTimer is not null)
        {
            _startupTrimTimer.Stop();
            _startupTrimTimer.Tick -= HandleStartupTrimTimerTick;
            _startupTrimTimer = null;
        }

        _localizationService.LanguageChanged -= HandleLanguageChanged;

        if (_window is not null)
        {
            _window.Activated -= HandleWindowActivated;
            _window.AppWindow.Changed -= HandleAppWindowChanged;
            _window.Closed -= HandleWindowClosed;
            _window = null;
        }

        _rootElement = null;
        _dispatcherQueue = null;
        WindowHandle = 0;
    }

    private void HandleLanguageChanged(object? sender, AppLanguage language)
    {
        ApplyTitle();
    }

    private void HandleWindowActivated(object sender, WindowActivatedEventArgs args)
    {
        if (_hasTrimmedStartupMemory || _window is null || _dispatcherQueue is null)
        {
            return;
        }

        _hasTrimmedStartupMemory = true;
        _window.Activated -= HandleWindowActivated;

        var timer = _dispatcherQueue.CreateTimer();
        timer.Interval = TimeSpan.FromMilliseconds(StartupTrimDelayMs);
        timer.IsRepeating = false;
        timer.Tick += HandleStartupTrimTimerTick;
        _startupTrimTimer = timer;
        timer.Start();
    }

    private void HandleStartupTrimTimerTick(DispatcherQueueTimer sender, object args)
    {
        sender.Tick -= HandleStartupTrimTimerTick;
        if (ReferenceEquals(_startupTrimTimer, sender))
        {
            _startupTrimTimer = null;
        }

        TrimProcessMemory();
    }

    private void HandleAppWindowChanged(AppWindow sender, AppWindowChangedEventArgs args)
    {
        if (args.DidPresenterChange &&
            sender.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized })
        {
            TrimProcessMemory();
        }
    }

    private void HandleWindowClosed(object sender, WindowEventArgs args)
    {
        DetachWindowEvents();
    }
}

using AutoClicker.Desktop.Services;
using AutoClicker.Win32;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Windows.Graphics;
using WinRT.Interop;

namespace AutoClicker.Desktop;

/// <summary>
/// The application window hosting the main view.
/// </summary>
public sealed partial class MainWindow : Window
{
    private const double DefaultWidthDip = 740;
    private const double DefaultHeightDip = 630;

    private readonly IThemeService _themeService;
    private bool _hasTrimmedStartupMemory;

    public MainWindow()
    {
        InitializeComponent();
        _themeService = App.Services.GetRequiredService<IThemeService>();
        _themeService.ThemeChanged += ThemeService_ThemeChanged;
        Activated += MainWindow_Activated;
        AppWindow.Changed += AppWindow_Changed;
        Closed += MainWindow_Closed;

        ApplyTheme();

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        if (AppWindowTitleBar.IsCustomizationSupported())
        {
            AppWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Standard;
        }
        var iconPath = Path.Combine(AppContext.BaseDirectory, "Assets", "AppIcon.ico");
        if (File.Exists(iconPath))
        {
            AppWindow.SetIcon(iconPath);
            AppWindow.SetTaskbarIcon(iconPath);
        }

        var windowHandle = WindowNative.GetWindowHandle(this);
        var scale = WindowDpiHelper.GetScaleFactor(windowHandle);
        AppWindow.Resize(new SizeInt32(
            (int)Math.Ceiling(DefaultWidthDip * scale),
            (int)Math.Ceiling(DefaultHeightDip * scale)));

        CenterWindow();
    }

    private void MainWindow_Activated(object sender, WindowActivatedEventArgs args)
    {
        if (_hasTrimmedStartupMemory)
        {
            return;
        }

        _hasTrimmedStartupMemory = true;
        Activated -= MainWindow_Activated;

        var timer = DispatcherQueue.CreateTimer();
        timer.Interval = TimeSpan.FromMilliseconds(500);
        timer.IsRepeating = false;
        timer.Tick += StartupTrimTimer_Tick;
        timer.Start();
    }

    private static void StartupTrimTimer_Tick(DispatcherQueueTimer sender, object args)
    {
        sender.Tick -= StartupTrimTimer_Tick;
        TrimProcessMemory();
    }

    private void AppWindow_Changed(AppWindow sender, AppWindowChangedEventArgs args)
    {
        if (args.DidPresenterChange &&
            sender.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized })
        {
            TrimProcessMemory();
        }
    }

    private static void TrimProcessMemory()
    {
        GC.Collect(GC.MaxGeneration, GCCollectionMode.Aggressive, blocking: true, compacting: true);
        _ = ProcessMemoryHelper.TrimWorkingSet();
    }

    private void MainWindow_Closed(object sender, WindowEventArgs args)
    {
        _themeService.ThemeChanged -= ThemeService_ThemeChanged;
        Activated -= MainWindow_Activated;
        AppWindow.Changed -= AppWindow_Changed;
        Closed -= MainWindow_Closed;
    }

    private void ThemeService_ThemeChanged(object? sender, EventArgs e)
    {
        ApplyTheme();
    }

    private void ApplyTheme()
    {
        var (elementTheme, titleBarTheme) = _themeService.ThemeMode switch
        {
            "Light" => (ElementTheme.Light, TitleBarTheme.Light),
            "Dark" => (ElementTheme.Dark, TitleBarTheme.Dark),
            _ => (ElementTheme.Default, TitleBarTheme.UseDefaultAppMode)
        };

        WindowRoot.RequestedTheme = elementTheme;
        if (AppWindowTitleBar.IsCustomizationSupported())
        {
            AppWindow.TitleBar.PreferredTheme = titleBarTheme;
        }
    }

    private void CenterWindow()
    {
        var displayArea = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Nearest);
        if (displayArea is not null)
        {
            var workArea = displayArea.WorkArea;
            var centeredPosition = new PointInt32(
                workArea.X + (workArea.Width - AppWindow.Size.Width) / 2,
                workArea.Y + (workArea.Height - AppWindow.Size.Height) / 2);
            AppWindow.Move(centeredPosition);
        }
    }
}

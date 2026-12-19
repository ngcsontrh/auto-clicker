using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace AutoClicker.Desktop.Services;

public interface IWindowService : IDisposable
{
    nint WindowHandle { get; }

    XamlRoot? XamlRoot { get; }

    void Attach(Window window, FrameworkElement rootElement, TitleBar titleBar);

    void ApplyTheme(ElementTheme elementTheme, TitleBarTheme titleBarTheme);

    bool RunOnUiThread(Action action);

    void Close();
}

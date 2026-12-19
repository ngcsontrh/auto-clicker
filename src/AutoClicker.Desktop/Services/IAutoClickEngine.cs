using AutoClicker.Desktop.Models;

namespace AutoClicker.Desktop.Services;

public interface IAutoClickEngine : IDisposable
{
    bool IsRunning { get; }

    event EventHandler<bool>? RunningStateChanged;

    event EventHandler<Exception>? Faulted;

    void Start(ClickConfiguration configuration);

    void RequestStop();
}

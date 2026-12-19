using AutoClicker.Desktop.Models;

namespace AutoClicker.Desktop.Services;

public interface ISettingsService
{
    AppSettings Current { get; }

    AppSettings Load();

    bool TryLoad(out AppSettings settings, out string? errorMessage);

    void Save(AppSettings settings);
}

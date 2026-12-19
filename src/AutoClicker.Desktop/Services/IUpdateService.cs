using AutoClicker.Desktop.Models;

namespace AutoClicker.Desktop.Services;

public interface IUpdateService : IDisposable
{
    ReleaseVersion CurrentVersion { get; }

    string CurrentVersionDisplay { get; }

    Task<UpdateCheckResult> CheckForUpdatesAsync(CancellationToken cancellationToken = default);

    Task<string> DownloadUpdatePackageAsync(
        UpdateReleaseInfo release,
        IProgress<double>? progress = null,
        CancellationToken cancellationToken = default);

    bool TryLaunchUpdaterAndApply(string packagePath, out string errorMessage);
}

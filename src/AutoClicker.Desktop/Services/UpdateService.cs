using System.Diagnostics;
using System.Net.Http.Headers;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Serialization;
using AutoClicker.Desktop.Models;

namespace AutoClicker.Desktop.Services;

public sealed class UpdateService : IUpdateService
{
    private const string RepositoryOwner = "ngcsontrh";
    private const string RepositoryName = "auto-clicker";
    private const string LatestReleaseApiUrl = $"https://api.github.com/repos/{RepositoryOwner}/{RepositoryName}/releases/latest";
    private const string UpdaterExecutableName = "AutoClicker.Updater.exe";
    private const string ChecksumsAssetName = "SHA256SUMS.txt";
    private const int DownloadBufferSize = 81920;

    private readonly HttpClient _httpClient;
    private readonly bool _ownsHttpClient;
    private bool _disposed;

    public UpdateService(HttpClient? httpClient = null)
    {
        CurrentVersion = ResolveCurrentVersion();
        CurrentVersionDisplay = $"v{CurrentVersion}";

        if (httpClient is not null)
        {
            _httpClient = httpClient;
            _ownsHttpClient = false;
        }
        else
        {
            _httpClient = new HttpClient
            {
                Timeout = TimeSpan.FromSeconds(30)
            };
            _httpClient.DefaultRequestHeaders.UserAgent.Add(
                new ProductInfoHeaderValue("AutoClicker", CurrentVersion.ToString()));
            _httpClient.DefaultRequestHeaders.Accept.Add(
                new MediaTypeWithQualityHeaderValue("application/vnd.github+json"));
            _ownsHttpClient = true;
        }
    }

    public ReleaseVersion CurrentVersion { get; }

    public string CurrentVersionDisplay { get; }

    public async Task<UpdateCheckResult> CheckForUpdatesAsync(CancellationToken cancellationToken = default)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);

        using var request = new HttpRequestMessage(HttpMethod.Get, LatestReleaseApiUrl);
        using var response = await _httpClient
            .SendAsync(request, HttpCompletionOption.ResponseHeadersRead, cancellationToken)
            .ConfigureAwait(false);
        _ = response.EnsureSuccessStatusCode();

        await using var contentStream = await response.Content
            .ReadAsStreamAsync(cancellationToken)
            .ConfigureAwait(false);
        var releaseDto = await JsonSerializer
            .DeserializeAsync(contentStream, UpdateJsonContext.Default.GitHubReleaseDto, cancellationToken)
            .ConfigureAwait(false);

        if (releaseDto is null ||
            string.IsNullOrWhiteSpace(releaseDto.TagName) ||
            !ReleaseVersion.TryParse(releaseDto.TagName, out var latestVersion))
        {
            throw new InvalidDataException("The GitHub release response did not contain a valid version tag.");
        }

        var releaseUrl = Uri.TryCreate(releaseDto.HtmlUrl, UriKind.Absolute, out var parsedReleaseUrl)
            ? parsedReleaseUrl
            : new Uri($"https://github.com/{RepositoryOwner}/{RepositoryName}/releases/latest");

        var expectedSuffix = $"-{GetCurrentRuntimeIdentifier()}.zip";
        GitHubAssetDto? packageAsset = null;
        GitHubAssetDto? checksumsAsset = null;

        if (releaseDto.Assets is not null)
        {
            foreach (var asset in releaseDto.Assets)
            {
                if (string.IsNullOrWhiteSpace(asset.Name) || string.IsNullOrWhiteSpace(asset.BrowserDownloadUrl))
                {
                    continue;
                }

                if (packageAsset is null &&
                    asset.Name.EndsWith(expectedSuffix, StringComparison.OrdinalIgnoreCase))
                {
                    packageAsset = asset;
                }
                else if (checksumsAsset is null &&
                    string.Equals(asset.Name, ChecksumsAssetName, StringComparison.OrdinalIgnoreCase))
                {
                    checksumsAsset = asset;
                }
            }
        }

        Uri? packageDownloadUrl = packageAsset is not null &&
            Uri.TryCreate(packageAsset.BrowserDownloadUrl, UriKind.Absolute, out var parsedPackageUrl)
                ? parsedPackageUrl
                : null;
        Uri? checksumsDownloadUrl = checksumsAsset is not null &&
            Uri.TryCreate(checksumsAsset.BrowserDownloadUrl, UriKind.Absolute, out var parsedChecksumsUrl)
                ? parsedChecksumsUrl
                : null;

        var latestRelease = new UpdateReleaseInfo(
            releaseDto.TagName,
            latestVersion,
            releaseUrl,
            packageDownloadUrl,
            packageAsset?.Name,
            checksumsDownloadUrl);

        return new UpdateCheckResult(
            latestVersion > CurrentVersion,
            CurrentVersion,
            latestRelease);
    }

    public async Task<string> DownloadUpdatePackageAsync(
        UpdateReleaseInfo release,
        IProgress<double>? progress = null,
        CancellationToken cancellationToken = default)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);
        ArgumentNullException.ThrowIfNull(release);

        if (release.PackageDownloadUrl is null || string.IsNullOrWhiteSpace(release.PackageAssetName))
        {
            throw new InvalidOperationException(
                $"No portable archive asset was found for {GetCurrentRuntimeIdentifier()}.");
        }

        var stagingDirectory = Path.Combine(
            Path.GetTempPath(),
            $"AutoClicker-Update-{Guid.NewGuid():N}");
        _ = Directory.CreateDirectory(stagingDirectory);

        var packageFileName = Path.GetFileName(release.PackageAssetName);
        var packagePath = Path.Combine(stagingDirectory, packageFileName);

        try
        {
            using var response = await _httpClient
                .GetAsync(release.PackageDownloadUrl, HttpCompletionOption.ResponseHeadersRead, cancellationToken)
                .ConfigureAwait(false);
            _ = response.EnsureSuccessStatusCode();

            var totalBytes = response.Content.Headers.ContentLength;
            await using (var sourceStream = await response.Content
                .ReadAsStreamAsync(cancellationToken)
                .ConfigureAwait(false))
            await using (var destinationStream = new FileStream(
                packagePath,
                FileMode.Create,
                FileAccess.Write,
                FileShare.None,
                DownloadBufferSize,
                useAsync: true))
            {
                var buffer = new byte[DownloadBufferSize];
                long totalRead = 0;

                while (true)
                {
                    var bytesRead = await sourceStream
                        .ReadAsync(buffer, cancellationToken)
                        .ConfigureAwait(false);
                    if (bytesRead == 0)
                    {
                        break;
                    }

                    await destinationStream
                        .WriteAsync(buffer.AsMemory(0, bytesRead), cancellationToken)
                        .ConfigureAwait(false);
                    totalRead += bytesRead;

                    if (totalBytes is > 0)
                    {
                        var percentage = Math.Clamp(totalRead * 100.0 / totalBytes.Value, 0, 100);
                        progress?.Report(percentage);
                    }
                }
            }

            if (release.ChecksumsDownloadUrl is not null)
            {
                await VerifyChecksumAsync(
                    packagePath,
                    packageFileName,
                    release.ChecksumsDownloadUrl,
                    cancellationToken).ConfigureAwait(false);
            }

            progress?.Report(100);
            return packagePath;
        }
        catch
        {
            CleanupDirectoryBestEffort(stagingDirectory);
            throw;
        }
    }

    public bool TryLaunchUpdaterAndApply(string packagePath, out string errorMessage)
    {
        ObjectDisposedException.ThrowIf(_disposed, this);

        if (string.IsNullOrWhiteSpace(packagePath) || !File.Exists(packagePath))
        {
            errorMessage = "The downloaded update package could not be found.";
            return false;
        }

        var targetDirectory = Path.TrimEndingDirectorySeparator(Path.GetFullPath(AppContext.BaseDirectory));
        var sourceUpdaterPath = Path.Combine(targetDirectory, UpdaterExecutableName);
        if (!File.Exists(sourceUpdaterPath))
        {
            errorMessage = $"{UpdaterExecutableName} was not found in the application directory.";
            return false;
        }

        var executableName = Path.GetFileName(Environment.ProcessPath);
        if (string.IsNullOrWhiteSpace(executableName))
        {
            executableName = "AutoClicker.exe";
        }

        var cleanupDirectory = Path.GetDirectoryName(packagePath);
        var stagedUpdaterDirectory = Path.Combine(
            Path.GetTempPath(),
            $"AutoClicker-Updater-{Guid.NewGuid():N}");
        var stagedUpdaterPath = Path.Combine(stagedUpdaterDirectory, UpdaterExecutableName);

        try
        {
            _ = Directory.CreateDirectory(stagedUpdaterDirectory);
            File.Copy(sourceUpdaterPath, stagedUpdaterPath, overwrite: true);

            var startInfo = new ProcessStartInfo
            {
                FileName = stagedUpdaterPath,
                WorkingDirectory = stagedUpdaterDirectory,
                UseShellExecute = false
            };

            startInfo.ArgumentList.Add("--pid");
            startInfo.ArgumentList.Add(Environment.ProcessId.ToString(System.Globalization.CultureInfo.InvariantCulture));
            startInfo.ArgumentList.Add("--zip");
            startInfo.ArgumentList.Add(packagePath);
            startInfo.ArgumentList.Add("--target");
            startInfo.ArgumentList.Add(targetDirectory);
            startInfo.ArgumentList.Add("--exe");
            startInfo.ArgumentList.Add(executableName);
            if (!string.IsNullOrWhiteSpace(cleanupDirectory))
            {
                startInfo.ArgumentList.Add("--cleanup");
                startInfo.ArgumentList.Add(cleanupDirectory);
            }

            if (Process.Start(startInfo) is null)
            {
                errorMessage = $"Failed to start {UpdaterExecutableName}.";
                return false;
            }

            errorMessage = string.Empty;
            return true;
        }
        catch (Exception exception) when (
            exception is IOException or UnauthorizedAccessException or System.ComponentModel.Win32Exception)
        {
            CleanupDirectoryBestEffort(stagedUpdaterDirectory);
            errorMessage = exception.Message;
            return false;
        }
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;
        if (_ownsHttpClient)
        {
            _httpClient.Dispose();
        }
    }

    private async Task VerifyChecksumAsync(
        string packagePath,
        string packageFileName,
        Uri checksumsDownloadUrl,
        CancellationToken cancellationToken)
    {
        var checksumsContent = await _httpClient
            .GetStringAsync(checksumsDownloadUrl, cancellationToken)
            .ConfigureAwait(false);

        if (!TryFindExpectedSha256(checksumsContent, packageFileName, out var expectedHash))
        {
            return;
        }

        await using var stream = File.OpenRead(packagePath);
        var actualHashBytes = await SHA256.HashDataAsync(stream, cancellationToken).ConfigureAwait(false);
        var actualHash = Convert.ToHexStringLower(actualHashBytes);

        if (!string.Equals(actualHash, expectedHash, StringComparison.OrdinalIgnoreCase))
        {
            throw new InvalidDataException("Downloaded update package failed SHA-256 checksum verification.");
        }
    }

    internal static bool TryFindExpectedSha256(string checksumsContent, string assetFileName, out string expectedHash)
    {
        expectedHash = string.Empty;
        if (string.IsNullOrWhiteSpace(checksumsContent) || string.IsNullOrWhiteSpace(assetFileName))
        {
            return false;
        }

        using var reader = new StringReader(checksumsContent);
        while (reader.ReadLine() is { } line)
        {
            var trimmed = line.Trim();
            if (string.IsNullOrEmpty(trimmed))
            {
                continue;
            }

            var separatorIndex = trimmed.IndexOfAny([' ', '\t']);
            if (separatorIndex <= 0)
            {
                continue;
            }

            var hashPart = trimmed[..separatorIndex].Trim();
            var namePart = trimmed[(separatorIndex + 1)..].Trim().TrimStart('*');
            if (string.Equals(namePart, assetFileName, StringComparison.OrdinalIgnoreCase) &&
                hashPart.Length == 64)
            {
                expectedHash = hashPart;
                return true;
            }
        }

        return false;
    }

    private static ReleaseVersion ResolveCurrentVersion()
    {
        var assembly = typeof(UpdateService).Assembly;
        var informationalVersion = assembly
            .GetCustomAttribute<AssemblyInformationalVersionAttribute>()?
            .InformationalVersion;
        if (ReleaseVersion.TryParse(informationalVersion, out var parsedInformational))
        {
            return parsedInformational;
        }

        var assemblyVersion = assembly.GetName().Version;
        return assemblyVersion is not null
            ? new ReleaseVersion(
                assemblyVersion.Major,
                assemblyVersion.Minor,
                Math.Max(0, assemblyVersion.Build),
                Math.Max(0, assemblyVersion.Revision))
            : new ReleaseVersion(1, 0, 0);
    }

    private static string GetCurrentRuntimeIdentifier() => RuntimeInformation.ProcessArchitecture switch
    {
        Architecture.Arm64 => "win-arm64",
        Architecture.X86 => "win-x86",
        _ => "win-x64"
    };

    private static void CleanupDirectoryBestEffort(string directoryPath)
    {
        try
        {
            if (Directory.Exists(directoryPath))
            {
                Directory.Delete(directoryPath, recursive: true);
            }
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
        {
            // Ignore temp cleanup errors.
        }
    }
}

internal sealed class GitHubReleaseDto
{
    [JsonPropertyName("tag_name")]
    public string? TagName { get; set; }

    [JsonPropertyName("html_url")]
    public string? HtmlUrl { get; set; }

    [JsonPropertyName("assets")]
    public GitHubAssetDto[]? Assets { get; set; }
}

internal sealed class GitHubAssetDto
{
    [JsonPropertyName("name")]
    public string? Name { get; set; }

    [JsonPropertyName("browser_download_url")]
    public string? BrowserDownloadUrl { get; set; }
}

[JsonSerializable(typeof(GitHubReleaseDto))]
internal sealed partial class UpdateJsonContext : JsonSerializerContext
{
}

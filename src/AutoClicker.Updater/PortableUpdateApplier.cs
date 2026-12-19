using System.Diagnostics;
using System.IO.Compression;

namespace AutoClicker.Updater;

internal static class PortableUpdateApplier
{
    private const int DefaultRetryAttempts = 20;
    private static readonly TimeSpan DefaultRetryDelay = TimeSpan.FromMilliseconds(250);

    public static bool WaitForProcessExit(int processId, TimeSpan timeout)
    {
        if (processId <= 0)
        {
            return true;
        }

        try
        {
            using var process = Process.GetProcessById(processId);
            if (process.HasExited)
            {
                return true;
            }

            return process.WaitForExit((int)Math.Clamp(timeout.TotalMilliseconds, 0, int.MaxValue));
        }
        catch (ArgumentException)
        {
            // Process already exited.
            return true;
        }
        catch (InvalidOperationException)
        {
            return true;
        }
    }

    public static void ApplyPackage(
        string packagePath,
        string targetDirectory,
        int maxRetryAttempts = DefaultRetryAttempts,
        TimeSpan? retryDelay = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(packagePath);
        ArgumentException.ThrowIfNullOrWhiteSpace(targetDirectory);

        if (!File.Exists(packagePath))
        {
            throw new FileNotFoundException("Update package was not found.", packagePath);
        }

        var delay = retryDelay ?? DefaultRetryDelay;
        var fullTargetDirectory = Path.GetFullPath(targetDirectory);
        _ = Directory.CreateDirectory(fullTargetDirectory);

        var targetPrefix = fullTargetDirectory.EndsWith(Path.DirectorySeparatorChar)
            ? fullTargetDirectory
            : fullTargetDirectory + Path.DirectorySeparatorChar;

        using var archive = ZipFile.OpenRead(packagePath);
        foreach (var entry in archive.Entries)
        {
            if (string.IsNullOrEmpty(entry.FullName))
            {
                continue;
            }

            var destinationPath = Path.GetFullPath(Path.Combine(fullTargetDirectory, entry.FullName));
            if (!destinationPath.StartsWith(targetPrefix, StringComparison.OrdinalIgnoreCase))
            {
                throw new InvalidDataException($"Archive entry '{entry.FullName}' resolves outside the target directory.");
            }

            // Directory entry
            if (entry.FullName.EndsWith('/') || entry.FullName.EndsWith('\\'))
            {
                _ = Directory.CreateDirectory(destinationPath);
                continue;
            }

            var parentDirectory = Path.GetDirectoryName(destinationPath);
            if (!string.IsNullOrEmpty(parentDirectory))
            {
                _ = Directory.CreateDirectory(parentDirectory);
            }

            ExtractEntryWithRetry(entry, destinationPath, maxRetryAttempts, delay);
        }
    }

    public static void LaunchUpdatedExecutable(string targetDirectory, string executableName)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(targetDirectory);
        ArgumentException.ThrowIfNullOrWhiteSpace(executableName);

        var executablePath = Path.Combine(Path.GetFullPath(targetDirectory), executableName);
        if (!File.Exists(executablePath))
        {
            throw new FileNotFoundException("Updated executable was not found.", executablePath);
        }

        var startInfo = new ProcessStartInfo
        {
            FileName = executablePath,
            WorkingDirectory = Path.GetFullPath(targetDirectory),
            UseShellExecute = false
        };

        _ = Process.Start(startInfo);
    }

    public static void CleanupBestEffort(string? path)
    {
        if (string.IsNullOrWhiteSpace(path))
        {
            return;
        }

        try
        {
            if (Directory.Exists(path))
            {
                Directory.Delete(path, recursive: true);
            }
            else if (File.Exists(path))
            {
                File.Delete(path);
            }
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
        {
            // Best-effort temp cleanup.
        }
    }

    private static void ExtractEntryWithRetry(
        ZipArchiveEntry entry,
        string destinationPath,
        int maxRetryAttempts,
        TimeSpan retryDelay)
    {
        var attempts = Math.Max(1, maxRetryAttempts);
        var tempDestination = destinationPath + ".updating";

        for (var attempt = 1; attempt <= attempts; attempt++)
        {
            try
            {
                entry.ExtractToFile(tempDestination, overwrite: true);
                File.Move(tempDestination, destinationPath, overwrite: true);
                return;
            }
            catch (Exception exception) when (
                attempt < attempts &&
                exception is IOException or UnauthorizedAccessException)
            {
                CleanupBestEffort(tempDestination);
                Thread.Sleep(retryDelay);
            }
            catch
            {
                CleanupBestEffort(tempDestination);
                throw;
            }
        }
    }
}

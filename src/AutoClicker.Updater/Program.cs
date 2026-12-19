using System.Globalization;

namespace AutoClicker.Updater;

internal static class Program
{
    private static readonly TimeSpan ParentExitTimeout = TimeSpan.FromSeconds(30);

    private static int Main(string[] args)
    {
        if (!UpdateArguments.TryParse(args, out var arguments, out var parseError) || arguments is null)
        {
            WriteLog($"Invalid updater arguments: {parseError}");
            return 2;
        }

        try
        {
            if (!PortableUpdateApplier.WaitForProcessExit(arguments.ProcessId, ParentExitTimeout))
            {
                WriteLog($"Timed out waiting for process {arguments.ProcessId} to exit.");
                return 3;
            }

            PortableUpdateApplier.ApplyPackage(arguments.PackagePath, arguments.TargetDirectory);
            PortableUpdateApplier.CleanupBestEffort(arguments.CleanupDirectory ?? arguments.PackagePath);
            PortableUpdateApplier.LaunchUpdatedExecutable(arguments.TargetDirectory, arguments.ExecutableName);
            return 0;
        }
        catch (Exception exception)
        {
            WriteLog($"Update failed: {exception}");
            return 1;
        }
    }

    private static void WriteLog(string message)
    {
        try
        {
            var logDirectory = Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "AutoClicker");
            _ = Directory.CreateDirectory(logDirectory);

            var logPath = Path.Combine(logDirectory, "updater.log");
            var timestamp = DateTimeOffset.UtcNow.ToString("O", CultureInfo.InvariantCulture);
            File.AppendAllText(logPath, $"[{timestamp}] {message}{Environment.NewLine}");
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
        {
            // Ignore logging failures in WinExe updater.
        }
    }
}

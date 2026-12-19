using System.Globalization;

namespace AutoClicker.Updater;

internal sealed record UpdateArguments(
    int ProcessId,
    string PackagePath,
    string TargetDirectory,
    string ExecutableName,
    string? CleanupDirectory)
{
    public const string PidOption = "--pid";
    public const string ZipOption = "--zip";
    public const string TargetOption = "--target";
    public const string ExeOption = "--exe";
    public const string CleanupOption = "--cleanup";

    public static bool TryParse(string[] args, out UpdateArguments? arguments, out string errorMessage)
    {
        ArgumentNullException.ThrowIfNull(args);

        arguments = null;
        var processId = 0;
        string? packagePath = null;
        string? targetDirectory = null;
        string? executableName = null;
        string? cleanupDirectory = null;

        for (var i = 0; i < args.Length; i++)
        {
            var option = args[i];
            if (i + 1 >= args.Length)
            {
                errorMessage = $"Missing value for option '{option}'.";
                return false;
            }

            var value = args[++i];
            switch (option)
            {
                case PidOption:
                    if (!int.TryParse(value, NumberStyles.Integer, CultureInfo.InvariantCulture, out processId) ||
                        processId < 0)
                    {
                        errorMessage = $"Invalid process ID '{value}'.";
                        return false;
                    }

                    break;

                case ZipOption:
                    packagePath = value;
                    break;

                case TargetOption:
                    targetDirectory = value;
                    break;

                case ExeOption:
                    executableName = value;
                    break;

                case CleanupOption:
                    cleanupDirectory = value;
                    break;

                default:
                    errorMessage = $"Unknown option '{option}'.";
                    return false;
            }
        }

        if (string.IsNullOrWhiteSpace(packagePath))
        {
            errorMessage = "Missing required --zip option.";
            return false;
        }

        if (string.IsNullOrWhiteSpace(targetDirectory))
        {
            errorMessage = "Missing required --target option.";
            return false;
        }

        if (string.IsNullOrWhiteSpace(executableName))
        {
            errorMessage = "Missing required --exe option.";
            return false;
        }

        var normalizedExeName = Path.GetFileName(executableName);
        if (!string.Equals(normalizedExeName, executableName, StringComparison.Ordinal) ||
            executableName.IndexOfAny(['\\', '/']) >= 0)
        {
            errorMessage = "The --exe option must be a file name without directory segments.";
            return false;
        }

        arguments = new UpdateArguments(
            processId,
            packagePath,
            targetDirectory,
            executableName,
            string.IsNullOrWhiteSpace(cleanupDirectory) ? null : cleanupDirectory);
        errorMessage = string.Empty;
        return true;
    }

    public static IReadOnlyList<string> BuildArgumentList(UpdateArguments arguments)
    {
        ArgumentNullException.ThrowIfNull(arguments);

        var result = new List<string>(10)
        {
            PidOption,
            arguments.ProcessId.ToString(CultureInfo.InvariantCulture),
            ZipOption,
            arguments.PackagePath,
            TargetOption,
            arguments.TargetDirectory,
            ExeOption,
            arguments.ExecutableName
        };

        if (!string.IsNullOrWhiteSpace(arguments.CleanupDirectory))
        {
            result.Add(CleanupOption);
            result.Add(arguments.CleanupDirectory);
        }

        return result;
    }
}

using System.Globalization;

namespace AutoClicker.Desktop.Models;

public readonly record struct ReleaseVersion(int Major, int Minor, int Patch, string? Prerelease = null)
    : IComparable<ReleaseVersion>
{
    public bool IsPrerelease => !string.IsNullOrEmpty(Prerelease);

    public static bool TryParse(string? text, out ReleaseVersion version)
    {
        version = default;
        if (string.IsNullOrWhiteSpace(text))
        {
            return false;
        }

        var span = text.AsSpan().Trim();
        if (span.Length > 0 && (span[0] == 'v' || span[0] == 'V'))
        {
            span = span[1..];
        }

        var buildMetadataIndex = span.IndexOf('+');
        if (buildMetadataIndex >= 0)
        {
            span = span[..buildMetadataIndex];
        }

        string? prerelease = null;
        var prereleaseIndex = span.IndexOf('-');
        if (prereleaseIndex >= 0)
        {
            prerelease = span[(prereleaseIndex + 1)..].ToString();
            span = span[..prereleaseIndex];
        }

        var firstDot = span.IndexOf('.');
        if (firstDot <= 0)
        {
            return false;
        }

        var remaining = span[(firstDot + 1)..];
        var secondDot = remaining.IndexOf('.');
        if (secondDot <= 0)
        {
            return false;
        }

        var majorSpan = span[..firstDot];
        var minorSpan = remaining[..secondDot];
        var patchSpan = remaining[(secondDot + 1)..];

        // Allow optional 4th numeric segment (e.g., AssemblyVersion 1.0.3.0)
        var thirdDot = patchSpan.IndexOf('.');
        if (thirdDot >= 0)
        {
            patchSpan = patchSpan[..thirdDot];
        }

        if (!int.TryParse(majorSpan, NumberStyles.None, CultureInfo.InvariantCulture, out var major) ||
            !int.TryParse(minorSpan, NumberStyles.None, CultureInfo.InvariantCulture, out var minor) ||
            !int.TryParse(patchSpan, NumberStyles.None, CultureInfo.InvariantCulture, out var patch))
        {
            return false;
        }

        version = new ReleaseVersion(major, minor, patch, string.IsNullOrEmpty(prerelease) ? null : prerelease);
        return true;
    }

    public int CompareTo(ReleaseVersion other)
    {
        var majorCompare = Major.CompareTo(other.Major);
        if (majorCompare != 0)
        {
            return majorCompare;
        }

        var minorCompare = Minor.CompareTo(other.Minor);
        if (minorCompare != 0)
        {
            return minorCompare;
        }

        var patchCompare = Patch.CompareTo(other.Patch);
        if (patchCompare != 0)
        {
            return patchCompare;
        }

        if (IsPrerelease != other.IsPrerelease)
        {
            return IsPrerelease ? -1 : 1;
        }

        return string.Compare(Prerelease, other.Prerelease, StringComparison.OrdinalIgnoreCase);
    }

    public static bool operator >(ReleaseVersion left, ReleaseVersion right) => left.CompareTo(right) > 0;

    public static bool operator <(ReleaseVersion left, ReleaseVersion right) => left.CompareTo(right) < 0;

    public static bool operator >=(ReleaseVersion left, ReleaseVersion right) => left.CompareTo(right) >= 0;

    public static bool operator <=(ReleaseVersion left, ReleaseVersion right) => left.CompareTo(right) <= 0;

    public override string ToString() => IsPrerelease
        ? string.Create(CultureInfo.InvariantCulture, $"{Major}.{Minor}.{Patch}-{Prerelease}")
        : string.Create(CultureInfo.InvariantCulture, $"{Major}.{Minor}.{Patch}");
}

public sealed record UpdateReleaseInfo(
    string TagName,
    ReleaseVersion Version,
    Uri ReleasePageUrl,
    Uri? PackageDownloadUrl,
    string? PackageAssetName,
    Uri? ChecksumsDownloadUrl);

public sealed record UpdateCheckResult(
    bool IsUpdateAvailable,
    ReleaseVersion CurrentVersion,
    UpdateReleaseInfo? LatestRelease);

using System.Globalization;

namespace AutoClicker.Desktop.Models;

public readonly record struct ReleaseVersion(
    int Major,
    int Minor,
    int Patch,
    int Revision = 0,
    string? Prerelease = null)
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
        var patchAndRevision = remaining[(secondDot + 1)..];

        var revision = 0;
        var thirdDot = patchAndRevision.IndexOf('.');
        ReadOnlySpan<char> patchSpan;
        if (thirdDot >= 0)
        {
            patchSpan = patchAndRevision[..thirdDot];
            var revisionSpan = patchAndRevision[(thirdDot + 1)..];
            if (revisionSpan.IsEmpty ||
                revisionSpan.Contains('.') ||
                !int.TryParse(revisionSpan, NumberStyles.None, CultureInfo.InvariantCulture, out revision))
            {
                return false;
            }
        }
        else
        {
            patchSpan = patchAndRevision;
        }

        if (!int.TryParse(majorSpan, NumberStyles.None, CultureInfo.InvariantCulture, out var major) ||
            !int.TryParse(minorSpan, NumberStyles.None, CultureInfo.InvariantCulture, out var minor) ||
            !int.TryParse(patchSpan, NumberStyles.None, CultureInfo.InvariantCulture, out var patch))
        {
            return false;
        }

        version = new ReleaseVersion(
            major,
            minor,
            patch,
            revision,
            string.IsNullOrEmpty(prerelease) ? null : prerelease);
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

        var revisionCompare = Revision.CompareTo(other.Revision);
        if (revisionCompare != 0)
        {
            return revisionCompare;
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

    public override string ToString()
    {
        var core = Revision > 0
            ? string.Create(CultureInfo.InvariantCulture, $"{Major}.{Minor}.{Patch}.{Revision}")
            : string.Create(CultureInfo.InvariantCulture, $"{Major}.{Minor}.{Patch}");

        return IsPrerelease ? $"{core}-{Prerelease}" : core;
    }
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

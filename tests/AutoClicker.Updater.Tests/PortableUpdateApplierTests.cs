using System.IO.Compression;
using AutoClicker.Updater;

namespace AutoClicker.Updater.Tests;

public sealed class PortableUpdateApplierTests : IDisposable
{
    private readonly string _tempRoot = Path.Combine(
        Path.GetTempPath(),
        $"AutoClicker-UpdaterTests-{Guid.NewGuid():N}");

    public PortableUpdateApplierTests()
    {
        _ = Directory.CreateDirectory(_tempRoot);
    }

    [Fact]
    public void ApplyPackage_ExtractsAndOverwritesFilesInTargetDirectory()
    {
        var targetDir = Path.Combine(_tempRoot, "target");
        _ = Directory.CreateDirectory(targetDir);
        File.WriteAllText(Path.Combine(targetDir, "AutoClicker.exe"), "old-binary");

        var zipPath = Path.Combine(_tempRoot, "update.zip");
        using (var archive = ZipFile.Open(zipPath, ZipArchiveMode.Create))
        {
            WriteEntry(archive, "AutoClicker.exe", "new-binary");
            WriteEntry(archive, "Assets/icon.txt", "icon-data");
        }

        PortableUpdateApplier.ApplyPackage(zipPath, targetDir);

        Assert.Equal("new-binary", File.ReadAllText(Path.Combine(targetDir, "AutoClicker.exe")));
        Assert.Equal("icon-data", File.ReadAllText(Path.Combine(targetDir, "Assets", "icon.txt")));
    }

    [Fact]
    public void ApplyPackage_RejectsZipSlipEntryOutsideTargetDirectory()
    {
        var targetDir = Path.Combine(_tempRoot, "target");
        _ = Directory.CreateDirectory(targetDir);

        var zipPath = Path.Combine(_tempRoot, "malicious.zip");
        using (var archive = ZipFile.Open(zipPath, ZipArchiveMode.Create))
        {
            WriteEntry(archive, "../escaped.txt", "evil");
        }

        _ = Assert.Throws<InvalidDataException>(() => PortableUpdateApplier.ApplyPackage(zipPath, targetDir));
        Assert.False(File.Exists(Path.Combine(_tempRoot, "escaped.txt")));
    }

    [Fact]
    public void ApplyPackage_MissingPackage_ThrowsFileNotFoundException()
    {
        var targetDir = Path.Combine(_tempRoot, "target");
        var missingZip = Path.Combine(_tempRoot, "does-not-exist.zip");

        _ = Assert.Throws<FileNotFoundException>(() => PortableUpdateApplier.ApplyPackage(missingZip, targetDir));
    }

    [Fact]
    public void WaitForProcessExit_ZeroOrNonExistentPid_ReturnsTrueImmediately()
    {
        Assert.True(PortableUpdateApplier.WaitForProcessExit(0, TimeSpan.FromMilliseconds(50)));
        Assert.True(PortableUpdateApplier.WaitForProcessExit(int.MaxValue, TimeSpan.FromMilliseconds(50)));
    }

    [Fact]
    public void CleanupBestEffort_DeletesDirectoryAndFiles()
    {
        var stagingDir = Path.Combine(_tempRoot, "staging");
        _ = Directory.CreateDirectory(stagingDir);
        File.WriteAllText(Path.Combine(stagingDir, "temp.zip"), "zip");

        PortableUpdateApplier.CleanupBestEffort(stagingDir);

        Assert.False(Directory.Exists(stagingDir));
    }

    public void Dispose()
    {
        PortableUpdateApplier.CleanupBestEffort(_tempRoot);
    }

    private static void WriteEntry(ZipArchive archive, string entryName, string content)
    {
        var entry = archive.CreateEntry(entryName);
        using var writer = new StreamWriter(entry.Open());
        writer.Write(content);
    }
}

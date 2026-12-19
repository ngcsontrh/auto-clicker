using System.Text.Json;
using System.Text.Json.Serialization;
using AutoClicker.Desktop.Models;

namespace AutoClicker.Desktop.Services;

public sealed class SettingsService : ISettingsService
{
    private readonly string _settingsPath = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "AutoClicker",
        "Settings.json");

    public AppSettings Current { get; private set; } = new();

    public AppSettings Load()
    {
        if (!File.Exists(_settingsPath))
        {
            Current = new AppSettings();
            return Current;
        }

        var json = File.ReadAllText(_settingsPath);
        var settings = JsonSerializer.Deserialize(json, SettingsJsonContext.Default.AppSettings)
            ?? throw new InvalidDataException("The settings file is empty.");

        if (!settings.IsValid)
        {
            throw new InvalidDataException("The settings file contains invalid values.");
        }

        Current = settings;
        return settings;
    }

    public bool TryLoad(out AppSettings settings, out string? errorMessage)
    {
        try
        {
            settings = Load();
            errorMessage = null;
            return true;
        }
        catch (Exception exception) when (
            exception is IOException or UnauthorizedAccessException or
            JsonException or InvalidDataException)
        {
            settings = new AppSettings();
            Current = settings;
            errorMessage = exception.Message;
            return false;
        }
    }

    public void Save(AppSettings settings)
    {
        ArgumentNullException.ThrowIfNull(settings);

        if (!settings.IsValid)
        {
            throw new InvalidDataException("The settings contain invalid values.");
        }

        var directory = Path.GetDirectoryName(_settingsPath)
            ?? throw new InvalidOperationException("The settings file path has no parent directory.");
        _ = Directory.CreateDirectory(directory);

        var json = JsonSerializer.Serialize(settings, SettingsJsonContext.Default.AppSettings);
        File.WriteAllText(_settingsPath, json);
        Current = settings;
    }
}

[JsonSourceGenerationOptions(WriteIndented = true)]
[JsonSerializable(typeof(AppSettings))]
internal sealed partial class SettingsJsonContext : JsonSerializerContext
{
}

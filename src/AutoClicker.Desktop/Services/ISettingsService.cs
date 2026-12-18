namespace AutoClicker.Desktop.Services;

public interface ISettingsService
{
    AppSettings Load();

    void Save(AppSettings settings);
}

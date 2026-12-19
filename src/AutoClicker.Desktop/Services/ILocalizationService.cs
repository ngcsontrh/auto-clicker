using AutoClicker.Desktop.Models;

namespace AutoClicker.Desktop.Services;

public interface ILocalizationService
{
    AppLanguage CurrentLanguage { get; }

    AppLanguage ResolvedLanguage { get; }

    LocalizedStrings Strings { get; }

    event EventHandler<AppLanguage>? LanguageChanged;

    void SetLanguage(AppLanguage language);

    string GetString(string key, string fallback);
}

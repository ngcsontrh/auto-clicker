using System.Globalization;
using System.Resources;
using AutoClicker.Desktop.Models;

namespace AutoClicker.Desktop.Services;

public sealed class LocalizationService : ILocalizationService
{
    private static readonly ResourceManager ResourceManager = new(
        "AutoClicker.Desktop.I18N.Resources",
        typeof(LocalizationService).Assembly);

    private CultureInfo _currentCulture;

    public LocalizationService()
    {
        CurrentLanguage = AppLanguage.System;
        ResolvedLanguage = AppLanguageMapper.ResolveEffectiveLanguage(AppLanguage.System);
        _currentCulture = AppLanguageMapper.ToResourceCulture(ResolvedLanguage);
        Strings = new LocalizedStrings(GetString);
    }

    public AppLanguage CurrentLanguage { get; private set; }

    public AppLanguage ResolvedLanguage { get; private set; }

    public LocalizedStrings Strings { get; }

    public event EventHandler<AppLanguage>? LanguageChanged;

    public void SetLanguage(AppLanguage language)
    {
        if (!Enum.IsDefined(language))
        {
            throw new ArgumentOutOfRangeException(nameof(language), language, "Select a valid language.");
        }

        var nextResolved = AppLanguageMapper.ResolveEffectiveLanguage(language);
        if (CurrentLanguage == language && ResolvedLanguage == nextResolved)
        {
            return;
        }

        var resolvedChanged = ResolvedLanguage != nextResolved;
        CurrentLanguage = language;
        ResolvedLanguage = nextResolved;

        if (resolvedChanged)
        {
            _currentCulture = AppLanguageMapper.ToResourceCulture(nextResolved);
            Strings.Refresh();
        }

        LanguageChanged?.Invoke(this, language);
    }

    public string GetString(string key, string fallback)
    {
        var value = ResourceManager.GetString(key, _currentCulture);
        return string.IsNullOrEmpty(value) ? fallback : value;
    }
}

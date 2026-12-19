using System.Globalization;

namespace AutoClicker.Desktop.Models;

public enum AppLanguage
{
    System = 0,
    English = 1,
    Vietnamese = 2,
    ChineseSimplified = 3
}

public static class AppLanguageMapper
{
    public const string SystemValue = "System";
    public const string EnglishValue = "en-US";
    public const string VietnameseValue = "vi-VN";
    public const string ChineseSimplifiedValue = "zh-CN";

    public static string ToSettingValue(AppLanguage language) => language switch
    {
        AppLanguage.System => SystemValue,
        AppLanguage.English => EnglishValue,
        AppLanguage.Vietnamese => VietnameseValue,
        AppLanguage.ChineseSimplified => ChineseSimplifiedValue,
        _ => throw new ArgumentOutOfRangeException(nameof(language), language, "Select a valid language.")
    };

    public static bool TryParse(string? value, out AppLanguage language)
    {
        switch (value)
        {
            case SystemValue:
                language = AppLanguage.System;
                return true;
            case EnglishValue:
                language = AppLanguage.English;
                return true;
            case VietnameseValue:
                language = AppLanguage.Vietnamese;
                return true;
            case ChineseSimplifiedValue:
                language = AppLanguage.ChineseSimplified;
                return true;
            default:
                language = AppLanguage.System;
                return false;
        }
    }

    public static AppLanguage ParseOrDefault(string? value) =>
        TryParse(value, out var language) ? language : AppLanguage.System;

    public static bool IsValid(string? value) =>
        TryParse(value, out _);

    public static AppLanguage ResolveEffectiveLanguage(AppLanguage language) =>
        language switch
        {
            AppLanguage.System => CultureInfo.CurrentUICulture.TwoLetterISOLanguageName.ToLowerInvariant() switch
            {
                "vi" => AppLanguage.Vietnamese,
                "zh" => AppLanguage.ChineseSimplified,
                _ => AppLanguage.English
            },
            AppLanguage.Vietnamese => AppLanguage.Vietnamese,
            AppLanguage.ChineseSimplified => AppLanguage.ChineseSimplified,
            _ => AppLanguage.English
        };

    public static CultureInfo ToResourceCulture(AppLanguage effectiveLanguage) =>
        effectiveLanguage switch
        {
            AppLanguage.Vietnamese => CultureInfo.GetCultureInfo(VietnameseValue),
            AppLanguage.ChineseSimplified => CultureInfo.GetCultureInfo(ChineseSimplifiedValue),
            _ => CultureInfo.InvariantCulture
        };
}

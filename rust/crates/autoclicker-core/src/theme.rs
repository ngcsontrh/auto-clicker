use crate::models::AppThemeMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedTheme {
    Light,
    Dark,
}

impl ResolvedTheme {
    pub fn from_mode(mode: AppThemeMode, system_prefers_dark: bool) -> Self {
        match mode {
            AppThemeMode::Light => Self::Light,
            AppThemeMode::Dark => Self::Dark,
            AppThemeMode::System => {
                if system_prefers_dark {
                    Self::Dark
                } else {
                    Self::Light
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    pub window_bg: u32,
    pub card_bg: u32,
    pub card_border: u32,
    pub input_bg: u32,
    pub input_border: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_text: u32,
    pub danger: u32,
    pub danger_bg: u32,
    pub subtle_bg: u32,
}

impl ThemePalette {
    pub const LIGHT: Self = Self {
        window_bg: 0xf3f3f3,
        card_bg: 0xffffff,
        card_border: 0xe5e5e5,
        input_bg: 0xfbfbfb,
        input_border: 0xd1d1d1,
        text_primary: 0x1a1a1a,
        text_secondary: 0x5f5f5f,
        accent: 0x0067c0,
        accent_hover: 0x1975c5,
        accent_text: 0xffffff,
        danger: 0xc42b1c,
        danger_bg: 0xfde7e9,
        subtle_bg: 0xebebeb,
    };

    pub const DARK: Self = Self {
        window_bg: 0x202020,
        card_bg: 0x2b2b2b,
        card_border: 0x383838,
        input_bg: 0x323232,
        input_border: 0x454545,
        text_primary: 0xffffff,
        text_secondary: 0xc5c5c5,
        accent: 0x60cdff,
        accent_hover: 0x4cc2ff,
        accent_text: 0x000000,
        danger: 0xff99a4,
        danger_bg: 0x442726,
        subtle_bg: 0x3a3a3a,
    };

    pub const fn for_theme(theme: ResolvedTheme) -> Self {
        match theme {
            ResolvedTheme::Light => Self::LIGHT,
            ResolvedTheme::Dark => Self::DARK,
        }
    }
}

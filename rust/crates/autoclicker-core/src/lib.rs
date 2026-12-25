pub mod engine;
pub mod i18n;
pub mod models;
pub mod platform;
pub mod settings;
pub mod theme;
pub mod update_client;

pub use engine::{AutoClickEngine, EngineEvent};
pub use i18n::{LocalizationService, LocalizedStrings};
pub use models::{
    is_valid_function_key, AppLanguage, AppSettings, AppThemeMode, ClickConfiguration,
    MouseButton, MouseClickType, Point, ReleaseVersion, UpdateCheckResult, UpdateReleaseInfo,
    FUNCTION_KEYS,
};
pub use platform::{
    HotkeyBackend, LocationPickerBackend, MouseBackend, NoopPlatformBackend, PlatformBackend,
    PlatformError, ProcessMemory, WindowHelper,
};
pub use settings::{SettingsError, SettingsService};
pub use theme::{ResolvedTheme, ThemePalette};

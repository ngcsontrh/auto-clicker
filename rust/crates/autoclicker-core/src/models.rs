use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use rand::RngExt;
use serde::{Deserialize, Serialize};

pub const FUNCTION_KEYS: [&str; 12] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
];

pub fn is_valid_function_key(key: &str) -> bool {
    FUNCTION_KEYS.contains(&key)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum MouseButton {
    #[default]
    Left = 0,
    Right = 1,
    Middle = 2,
}

impl MouseButton {
    pub fn from_index(index: i32) -> Option<Self> {
        match index {
            0 => Some(Self::Left),
            1 => Some(Self::Right),
            2 => Some(Self::Middle),
            _ => None,
        }
    }

    pub const fn as_index(self) -> i32 {
        self as i32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum MouseClickType {
    #[default]
    SingleClick = 0,
    DoubleClick = 1,
}

impl MouseClickType {
    pub fn from_index(index: i32) -> Option<Self> {
        match index {
            0 => Some(Self::SingleClick),
            1 => Some(Self::DoubleClick),
            _ => None,
        }
    }

    pub const fn as_index(self) -> i32 {
        self as i32
    }

    pub const fn click_count(self) -> usize {
        match self {
            Self::SingleClick => 1,
            Self::DoubleClick => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum AppLanguage {
    #[default]
    System = 0,
    English = 1,
    Vietnamese = 2,
    ChineseSimplified = 3,
}

impl AppLanguage {
    pub const SYSTEM_VALUE: &'static str = "System";
    pub const ENGLISH_VALUE: &'static str = "en-US";
    pub const VIETNAMESE_VALUE: &'static str = "vi-VN";
    pub const CHINESE_SIMPLIFIED_VALUE: &'static str = "zh-CN";

    pub const fn to_setting_value(self) -> &'static str {
        match self {
            Self::System => Self::SYSTEM_VALUE,
            Self::English => Self::ENGLISH_VALUE,
            Self::Vietnamese => Self::VIETNAMESE_VALUE,
            Self::ChineseSimplified => Self::CHINESE_SIMPLIFIED_VALUE,
        }
    }

    pub fn parse_setting_value(value: &str) -> Option<Self> {
        match value {
            Self::SYSTEM_VALUE => Some(Self::System),
            Self::ENGLISH_VALUE => Some(Self::English),
            Self::VIETNAMESE_VALUE => Some(Self::Vietnamese),
            Self::CHINESE_SIMPLIFIED_VALUE => Some(Self::ChineseSimplified),
            _ => None,
        }
    }

    pub fn is_valid_setting_value(value: &str) -> bool {
        Self::parse_setting_value(value).is_some()
    }

    pub fn resolve_effective(self, locale_hint: Option<&str>) -> Self {
        match self {
            Self::System => {
                let code = locale_hint
                    .unwrap_or("en")
                    .to_ascii_lowercase();
                if code.starts_with("vi") {
                    Self::Vietnamese
                } else if code.starts_with("zh") {
                    Self::ChineseSimplified
                } else {
                    Self::English
                }
            }
            other => other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[repr(u8)]
pub enum AppThemeMode {
    #[default]
    System = 0,
    Light = 1,
    Dark = 2,
}

impl AppThemeMode {
    pub const SYSTEM_VALUE: &'static str = "System";
    pub const LIGHT_VALUE: &'static str = "Light";
    pub const DARK_VALUE: &'static str = "Dark";

    pub const fn to_setting_value(self) -> &'static str {
        match self {
            Self::System => Self::SYSTEM_VALUE,
            Self::Light => Self::LIGHT_VALUE,
            Self::Dark => Self::DARK_VALUE,
        }
    }

    pub fn parse_setting_value(value: &str) -> Option<Self> {
        match value {
            Self::SYSTEM_VALUE => Some(Self::System),
            Self::LIGHT_VALUE => Some(Self::Light),
            Self::DARK_VALUE => Some(Self::Dark),
            _ => None,
        }
    }

    pub fn is_valid_setting_value(value: &str) -> bool {
        Self::parse_setting_value(value).is_some()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClickConfiguration {
    pub base_interval: Duration,
    pub is_random_offset_enabled: bool,
    pub random_offset_ms: f64,
    pub button: MouseButton,
    pub click_type: MouseClickType,
    pub repeat_until_stopped: bool,
    pub repeat_count: u64,
    pub fixed_position: Option<Point>,
}

impl ClickConfiguration {
    pub fn compute_next_interval_with_sample(&self, unit_sample_0_to_1: f64) -> Duration {
        let mut interval_ms = self.base_interval.as_secs_f64() * 1000.0;
        if self.is_random_offset_enabled {
            let clamped = unit_sample_0_to_1.clamp(0.0, 1.0);
            let offset = (clamped * 2.0 - 1.0) * self.random_offset_ms;
            interval_ms = (interval_ms + offset).max(0.0);
        }
        Duration::from_secs_f64(interval_ms / 1000.0)
    }

    pub fn compute_next_interval(&self) -> Duration {
        if !self.is_random_offset_enabled {
            return self.base_interval;
        }
        let sample: f64 = rand::rng().random();
        self.compute_next_interval_with_sample(sample)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AppSettings {
    pub interval_hours: f64,
    pub interval_minutes: f64,
    pub interval_seconds: f64,
    pub interval_milliseconds: f64,
    pub is_random_offset_enabled: bool,
    pub random_offset_milliseconds: f64,
    pub mouse_button_index: i32,
    pub click_type_index: i32,
    pub repeat_count: f64,
    pub repeat_until_stopped: bool,
    pub use_current_location: bool,
    pub cursor_x: f64,
    pub cursor_y: f64,
    pub hotkey_key: String,
    pub theme_mode: String,
    pub language: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            interval_hours: 0.0,
            interval_minutes: 0.0,
            interval_seconds: 0.0,
            interval_milliseconds: 100.0,
            is_random_offset_enabled: false,
            random_offset_milliseconds: 40.0,
            mouse_button_index: 0,
            click_type_index: 0,
            repeat_count: 1.0,
            repeat_until_stopped: true,
            use_current_location: true,
            cursor_x: 0.0,
            cursor_y: 0.0,
            hotkey_key: "F6".to_string(),
            theme_mode: AppThemeMode::SYSTEM_VALUE.to_string(),
            language: AppLanguage::SYSTEM_VALUE.to_string(),
        }
    }
}

impl AppSettings {
    pub fn is_valid(&self) -> bool {
        self.interval_hours.is_finite()
            && self.interval_hours >= 0.0
            && self.interval_minutes.is_finite()
            && self.interval_minutes >= 0.0
            && self.interval_seconds.is_finite()
            && self.interval_seconds >= 0.0
            && self.interval_milliseconds.is_finite()
            && self.interval_milliseconds >= 0.0
            && self.random_offset_milliseconds.is_finite()
            && self.random_offset_milliseconds >= 0.0
            && MouseButton::from_index(self.mouse_button_index).is_some()
            && MouseClickType::from_index(self.click_type_index).is_some()
            && self.repeat_count.is_finite()
            && self.repeat_count >= 1.0
            && self.cursor_x.is_finite()
            && self.cursor_y.is_finite()
            && is_valid_function_key(&self.hotkey_key)
            && AppThemeMode::is_valid_setting_value(&self.theme_mode)
            && AppLanguage::is_valid_setting_value(&self.language)
    }

    pub fn to_click_configuration(&self) -> ClickConfiguration {
        let total_ms = self.interval_hours * 3_600_000.0
            + self.interval_minutes * 60_000.0
            + self.interval_seconds * 1_000.0
            + self.interval_milliseconds;

        let fixed_position = if self.use_current_location {
            None
        } else {
            Some(Point::new(
                self.cursor_x.round() as i32,
                self.cursor_y.round() as i32,
            ))
        };

        ClickConfiguration {
            base_interval: Duration::from_secs_f64((total_ms / 1000.0).max(0.0)),
            is_random_offset_enabled: self.is_random_offset_enabled,
            random_offset_ms: self.random_offset_milliseconds.max(0.0),
            button: MouseButton::from_index(self.mouse_button_index).unwrap_or_default(),
            click_type: MouseClickType::from_index(self.click_type_index).unwrap_or_default(),
            repeat_until_stopped: self.repeat_until_stopped,
            repeat_count: self.repeat_count.round().max(1.0) as u64,
            fixed_position,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReleaseVersion {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl ReleaseVersion {
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn display_tag(self) -> String {
        format!("v{self}")
    }
}

impl fmt::Display for ReleaseVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl FromStr for ReleaseVersion {
    type Err = String;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let trimmed = raw.trim().trim_start_matches(['v', 'V']);
        let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
        let mut parts = core.split('.');
        let major = parts
            .next()
            .ok_or_else(|| format!("Invalid version '{raw}'"))?
            .parse::<u64>()
            .map_err(|_| format!("Invalid major version in '{raw}'"))?;
        let minor = parts
            .next()
            .unwrap_or("0")
            .parse::<u64>()
            .map_err(|_| format!("Invalid minor version in '{raw}'"))?;
        let patch = parts
            .next()
            .unwrap_or("0")
            .parse::<u64>()
            .map_err(|_| format!("Invalid patch version in '{raw}'"))?;

        if parts.next().is_some() {
            return Err(format!("Too many version segments in '{raw}'"));
        }

        Ok(Self::new(major, minor, patch))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateReleaseInfo {
    pub tag_name: String,
    pub version: ReleaseVersion,
    pub release_url: String,
    pub package_download_url: Option<String>,
    pub checksums_download_url: Option<String>,
    pub package_asset_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateCheckResult {
    pub current_version: ReleaseVersion,
    pub latest_release: UpdateReleaseInfo,
}

impl UpdateCheckResult {
    pub fn is_update_available(&self) -> bool {
        self.latest_release.version > self.current_version
    }
}

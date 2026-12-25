use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use autoclicker_core::update_client::{
    find_checksum_for_asset, parse_release_response, verify_sha256,
};
use autoclicker_core::{
    AppLanguage, AppSettings, AppThemeMode, AutoClickEngine, ClickConfiguration, EngineEvent,
    LocalizationService, MouseBackend, MouseButton, MouseClickType, PlatformError, Point,
    ReleaseVersion, SettingsService,
};

struct RecordingMouse {
    calls: AtomicUsize,
    fail_after: Option<usize>,
}

impl RecordingMouse {
    fn new(fail_after: Option<usize>) -> Self {
        Self {
            calls: AtomicUsize::new(0),
            fail_after,
        }
    }

    fn count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl MouseBackend for RecordingMouse {
    fn click(
        &self,
        _button: MouseButton,
        _click_type: MouseClickType,
        _position: Option<Point>,
        cancel: &AtomicBool,
    ) -> Result<(), PlatformError> {
        if cancel.load(Ordering::SeqCst) {
            return Err(PlatformError::Cancelled);
        }
        let n = self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some(limit) = self.fail_after {
            if n >= limit {
                return Err(PlatformError::Os("simulated failure".to_string()));
            }
        }
        Ok(())
    }

    fn cursor_position(&self) -> Result<Point, PlatformError> {
        Ok(Point::new(100, 200))
    }
}

#[test]
fn compute_interval_with_and_without_random_offset() {
    let mut cfg = ClickConfiguration {
        base_interval: Duration::from_millis(100),
        is_random_offset_enabled: false,
        random_offset_ms: 40.0,
        button: MouseButton::Left,
        click_type: MouseClickType::SingleClick,
        repeat_until_stopped: true,
        repeat_count: 1,
        fixed_position: None,
    };

    assert_eq!(
        cfg.compute_next_interval_with_sample(0.0),
        Duration::from_millis(100)
    );

    cfg.is_random_offset_enabled = true;
    assert_eq!(
        cfg.compute_next_interval_with_sample(0.0),
        Duration::from_millis(60)
    );
    assert_eq!(
        cfg.compute_next_interval_with_sample(0.5),
        Duration::from_millis(100)
    );
    assert_eq!(
        cfg.compute_next_interval_with_sample(1.0),
        Duration::from_millis(140)
    );

    cfg.base_interval = Duration::from_millis(10);
    assert_eq!(
        cfg.compute_next_interval_with_sample(0.0),
        Duration::from_millis(0)
    );
}

#[test]
fn settings_roundtrip_and_validation() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Settings.json");
    let mut service = SettingsService::new(path);

    let defaults = service.load().unwrap().clone();
    assert!(defaults.is_valid());
    assert_eq!(defaults.hotkey_key, "F6");

    let custom = AppSettings {
        interval_milliseconds: 250.0,
        hotkey_key: "F8".to_string(),
        theme_mode: AppThemeMode::Dark.to_setting_value().to_string(),
        language: AppLanguage::Vietnamese.to_setting_value().to_string(),
        ..defaults
    };
    service.save(custom.clone()).unwrap();

    let mut reloaded = SettingsService::new(service.path().to_path_buf());
    assert_eq!(reloaded.load().unwrap(), &custom);

    let invalid = AppSettings {
        hotkey_key: "X9".to_string(),
        ..custom
    };
    assert!(!invalid.is_valid());
    assert!(reloaded.save(invalid).is_err());
}

#[test]
fn engine_runs_fixed_repeat_count_and_stops() {
    let mouse = Arc::new(RecordingMouse::new(None));
    let engine = AutoClickEngine::new(mouse.clone());
    let events: Arc<Mutex<Vec<EngineEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let events_cb = Arc::clone(&events);

    let cfg = ClickConfiguration {
        base_interval: Duration::from_millis(20),
        is_random_offset_enabled: false,
        random_offset_ms: 0.0,
        button: MouseButton::Left,
        click_type: MouseClickType::SingleClick,
        repeat_until_stopped: false,
        repeat_count: 3,
        fixed_position: Some(Point::new(10, 20)),
    };

    engine.start(cfg, move |ev| {
        events_cb.lock().unwrap().push(ev);
    });
    engine.wait();

    assert_eq!(mouse.count(), 3);
    assert!(!engine.is_running());
    let recorded = events.lock().unwrap();
    assert_eq!(recorded.first(), Some(&EngineEvent::RunningChanged(true)));
    assert_eq!(recorded.last(), Some(&EngineEvent::RunningChanged(false)));
}

#[test]
fn localization_resolves_all_supported_languages() {
    let mut loc = LocalizationService::new(AppLanguage::English);
    assert_eq!(loc.strings().start_button_prefix, "Start");

    loc.set_language(AppLanguage::Vietnamese);
    assert_eq!(loc.strings().start_button_prefix, "Bắt đầu");

    loc.set_language(AppLanguage::ChineseSimplified);
    assert_eq!(loc.strings().start_button_prefix, "开始");
}

#[test]
fn release_parser_and_sha256_verification() {
    let json = r#"{
        "tag_name": "v1.4.2",
        "html_url": "https://github.com/ngcsontrh/auto-clicker/releases/tag/v1.4.2",
        "assets": [
            { "name": "AutoClicker-v1.4.2-linux-x64.tar.gz", "browser_download_url": "https://example.com/app.tar.gz" },
            { "name": "SHA256SUMS.txt", "browser_download_url": "https://example.com/SHA256SUMS.txt" }
        ]
    }"#;

    let result = parse_release_response(json, ReleaseVersion::new(1, 3, 0), "linux-x64").unwrap();
    assert!(result.is_update_available());
    assert_eq!(
        result.latest_release.package_asset_name.as_deref(),
        Some("AutoClicker-v1.4.2-linux-x64.tar.gz")
    );

    let data = b"hello autoclicker";
    let expected = "7d69be8f2205e88e6b4f1b73e41f15fd9b7fa608c0ef771be78a3a3d29300e60";
    // Verify checksum parser works with 64-char hex entries.
    let sums = format!("{expected}  AutoClicker-v1.4.2-linux-x64.tar.gz\n");
    assert_eq!(
        find_checksum_for_asset(&sums, "AutoClicker-v1.4.2-linux-x64.tar.gz").as_deref(),
        Some(expected)
    );
    assert!(!verify_sha256(data, "0".repeat(64).as_str()));
}

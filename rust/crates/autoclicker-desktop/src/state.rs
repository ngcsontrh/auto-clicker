use std::str::FromStr;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};

use autoclicker_core::update_client::{
    download_and_verify_update, fetch_latest_release, launch_updater,
};
use autoclicker_core::{
    AppLanguage, AppSettings, AppThemeMode, AutoClickEngine, EngineEvent, LocalizationService,
    LocalizedStrings, MouseButton, MouseClickType, PlatformBackend, PlatformError, Point,
    ReleaseVersion, ResolvedTheme, SettingsService, ThemePalette, UpdateCheckResult,
    UpdateReleaseInfo,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate(String),
    Available(UpdateReleaseInfo),
    Downloading(String),
    Error(String),
}

#[cfg_attr(not(feature = "gpui-ui"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericField {
    Hours,
    Minutes,
    Seconds,
    Milliseconds,
    RandomOffsetMs,
    RepeatCount,
    CursorX,
    CursorY,
}

impl NumericField {
    pub fn allow_negative(self) -> bool {
        matches!(self, Self::CursorX | Self::CursorY)
    }

    pub fn min_value(self) -> f64 {
        match self {
            Self::RepeatCount => 1.0,
            Self::CursorX | Self::CursorY => -32_768.0,
            _ => 0.0,
        }
    }

    pub fn step(self) -> f64 {
        match self {
            Self::Milliseconds => 10.0,
            Self::RandomOffsetMs => 5.0,
            Self::CursorX | Self::CursorY => 10.0,
            _ => 1.0,
        }
    }
}

pub enum UiEvent {
    HotkeyPressed,
    Engine(EngineEvent),
    LocationPicked(Result<Point, PlatformError>),
    UpdateChecked(Result<UpdateCheckResult, String>),
    UpdateReady(Result<(std::path::PathBuf, std::path::PathBuf), String>),
}

#[cfg_attr(not(feature = "gpui-ui"), allow(dead_code))]
pub struct AppController {
    pub settings_service: SettingsService,
    pub settings: AppSettings,
    pub localization: LocalizationService,
    pub backend: Arc<dyn PlatformBackend>,
    pub engine: AutoClickEngine,
    pub status_error: Option<String>,
    pub status_info: Option<String>,
    pub hotkey_modal_open: bool,
    pub is_picking_location: bool,
    pub active_field: Option<NumericField>,
    pub field_buffer: String,
    pub update_state: UpdateState,
    pub should_quit_for_update: bool,
    event_tx: mpsc::Sender<UiEvent>,
    event_rx: mpsc::Receiver<UiEvent>,
    pick_cancel: Option<Arc<AtomicBool>>,
}

#[cfg_attr(not(feature = "gpui-ui"), allow(dead_code))]
impl AppController {
    pub fn new(backend: Arc<dyn PlatformBackend>) -> Self {
        let mut settings_service = SettingsService::with_default_path();
        let status_error = settings_service.load().err().map(|e| e.to_string());
        let settings = settings_service.current().clone();
        let lang = AppLanguage::parse_setting_value(&settings.language).unwrap_or_default();
        let localization = LocalizationService::new(lang);
        let mouse: Arc<dyn autoclicker_core::MouseBackend> = Arc::new(BackendMouseAdapter {
            backend: Arc::clone(&backend),
        });
        let engine = AutoClickEngine::new(mouse);
        let (event_tx, event_rx) = mpsc::channel();

        let mut controller = Self {
            settings_service,
            settings,
            localization,
            backend,
            engine,
            status_error,
            status_info: None,
            hotkey_modal_open: false,
            is_picking_location: false,
            active_field: None,
            field_buffer: String::new(),
            update_state: UpdateState::Idle,
            should_quit_for_update: false,
            event_tx,
            event_rx,
            pick_cancel: None,
        };

        // Sync saved hotkey into backend and start listening immediately.
        let saved_key = controller.settings.hotkey_key.clone();
        let _ = controller.backend.hotkey().set_key(&saved_key);
        controller.start_hotkey_listener();
        controller
    }

    pub fn current_version() -> ReleaseVersion {
        ReleaseVersion::from_str(env!("CARGO_PKG_VERSION"))
            .unwrap_or_else(|_| ReleaseVersion::new(0, 1, 0))
    }

    pub fn check_for_updates(&mut self) {
        if matches!(
            self.update_state,
            UpdateState::Checking | UpdateState::Downloading(_)
        ) {
            return;
        }
        self.update_state = UpdateState::Checking;
        let tx = self.event_tx.clone();
        let current = Self::current_version();
        std::thread::Builder::new()
            .name("update-checker".to_string())
            .spawn(move || {
                let result = fetch_latest_release(current);
                let _ = tx.send(UiEvent::UpdateChecked(result));
            })
            .ok();
    }

    pub fn start_update_download(&mut self) {
        let release = match &self.update_state {
            UpdateState::Available(info) => info.clone(),
            _ => return,
        };
        let tag = release.tag_name.clone();
        self.update_state = UpdateState::Downloading(tag);
        let tx = self.event_tx.clone();
        let current = Self::current_version();
        std::thread::Builder::new()
            .name("update-downloader".to_string())
            .spawn(move || {
                let result = download_and_verify_update(&release, current);
                let _ = tx.send(UiEvent::UpdateReady(result));
            })
            .ok();
    }

    pub fn dismiss_update_status(&mut self) {
        self.update_state = UpdateState::Idle;
    }

    pub fn start_hotkey_listener(&mut self) {
        let tx = self.event_tx.clone();
        let callback = Arc::new(move || {
            let _ = tx.send(UiEvent::HotkeyPressed);
        });
        if let Err(err) = self.backend.hotkey().start(callback) {
            // Only show error when backend isn't the headless noop stub.
            if self.backend.name() != "noop" {
                self.status_error = Some(format!("{}: {err}", self.strings().error_title_hotkey));
            }
        }
    }

    /// Drains any pending background events (global hotkey, engine state, picked coords, updates).
    /// Returns `true` if UI should repaint.
    pub fn drain_events(&mut self) -> bool {
        let mut dirty = false;
        while let Ok(event) = self.event_rx.try_recv() {
            dirty = true;
            match event {
                UiEvent::HotkeyPressed => {
                    self.toggle_start_stop();
                }
                UiEvent::Engine(EngineEvent::RunningChanged(_)) => {}
                UiEvent::Engine(EngineEvent::Faulted(err)) => {
                    self.status_error =
                        Some(format!("{}: {err}", self.strings().error_title_auto_click));
                }
                UiEvent::LocationPicked(Ok(point)) => {
                    self.is_picking_location = false;
                    self.pick_cancel = None;
                    self.settings.use_current_location = false;
                    self.settings.cursor_x = point.x as f64;
                    self.settings.cursor_y = point.y as f64;
                    self.status_error = None;
                    self.status_info = None;
                    self.persist_settings();
                }
                UiEvent::LocationPicked(Err(PlatformError::Cancelled)) => {
                    self.is_picking_location = false;
                    self.pick_cancel = None;
                    self.status_info = None;
                }
                UiEvent::LocationPicked(Err(err)) => {
                    self.is_picking_location = false;
                    self.pick_cancel = None;
                    self.status_info = None;
                    self.status_error =
                        Some(format!("{}: {err}", self.strings().error_title_location_pick));
                }
                UiEvent::UpdateChecked(Ok(check)) => {
                    if check.is_update_available() {
                        self.update_state = UpdateState::Available(check.latest_release);
                    } else {
                        self.update_state =
                            UpdateState::UpToDate(check.current_version.display_tag());
                    }
                }
                UiEvent::UpdateChecked(Err(err)) => {
                    self.update_state = UpdateState::Error(err);
                }
                UiEvent::UpdateReady(Ok((package_path, cleanup_dir))) => {
                    match launch_updater(&package_path, &cleanup_dir) {
                        Ok(()) => {
                            self.should_quit_for_update = true;
                        }
                        Err(err) => {
                            self.update_state = UpdateState::Error(err);
                        }
                    }
                }
                UiEvent::UpdateReady(Err(err)) => {
                    self.update_state = UpdateState::Error(err);
                }
            }
        }
        dirty
    }

    pub fn strings(&self) -> &'static LocalizedStrings {
        self.localization.strings()
    }

    pub fn theme_mode(&self) -> AppThemeMode {
        AppThemeMode::parse_setting_value(&self.settings.theme_mode).unwrap_or_default()
    }

    pub fn palette(&self, system_prefers_dark: bool) -> ThemePalette {
        ThemePalette::for_theme(ResolvedTheme::from_mode(
            self.theme_mode(),
            system_prefers_dark,
        ))
    }

    pub fn set_language(&mut self, language: AppLanguage) {
        self.settings.language = language.to_setting_value().to_string();
        self.localization.set_language(language);
        self.persist_settings();
    }

    pub fn set_theme_mode(&mut self, mode: AppThemeMode) {
        self.settings.theme_mode = mode.to_setting_value().to_string();
        self.persist_settings();
    }

    pub fn set_mouse_button(&mut self, button: MouseButton) {
        self.settings.mouse_button_index = button.as_index();
        self.persist_settings();
    }

    pub fn set_click_type(&mut self, click_type: MouseClickType) {
        self.settings.click_type_index = click_type.as_index();
        self.persist_settings();
    }

    pub fn set_random_offset_enabled(&mut self, enabled: bool) {
        self.settings.is_random_offset_enabled = enabled;
        self.persist_settings();
    }

    pub fn set_repeat_until_stopped(&mut self, until_stopped: bool) {
        self.settings.repeat_until_stopped = until_stopped;
        self.persist_settings();
    }

    pub fn set_use_current_location(&mut self, use_current: bool) {
        self.settings.use_current_location = use_current;
        self.persist_settings();
    }

    pub fn field_value(&self, field: NumericField) -> f64 {
        match field {
            NumericField::Hours => self.settings.interval_hours,
            NumericField::Minutes => self.settings.interval_minutes,
            NumericField::Seconds => self.settings.interval_seconds,
            NumericField::Milliseconds => self.settings.interval_milliseconds,
            NumericField::RandomOffsetMs => self.settings.random_offset_milliseconds,
            NumericField::RepeatCount => self.settings.repeat_count,
            NumericField::CursorX => self.settings.cursor_x,
            NumericField::CursorY => self.settings.cursor_y,
        }
    }

    pub fn field_display(&self, field: NumericField) -> String {
        if self.active_field == Some(field) {
            return self.field_buffer.clone();
        }
        format!("{}", self.field_value(field).round() as i64)
    }

    pub fn begin_edit_field(&mut self, field: NumericField) {
        if self.active_field != Some(field) {
            self.commit_active_field();
            self.active_field = Some(field);
            self.field_buffer = format!("{}", self.field_value(field).round() as i64);
        }
    }

    pub fn push_field_char(&mut self, ch: char) {
        let Some(field) = self.active_field else {
            return;
        };
        let valid_char = ch.is_ascii_digit()
            || (ch == '-' && field.allow_negative() && self.field_buffer.is_empty());
        if valid_char && self.field_buffer.len() < 9 {
            self.field_buffer.push(ch);
        }
    }

    pub fn pop_field_char(&mut self) {
        if self.active_field.is_some() {
            self.field_buffer.pop();
        }
    }

    pub fn commit_active_field(&mut self) {
        let Some(field) = self.active_field.take() else {
            return;
        };
        let parsed = self.field_buffer.parse::<f64>().unwrap_or(field.min_value());
        self.apply_field_value(field, parsed);
        self.field_buffer.clear();
    }

    pub fn step_field(&mut self, field: NumericField, delta_steps: i32) {
        if self.active_field == Some(field) {
            self.commit_active_field();
        }
        let next = self.field_value(field) + field.step() * delta_steps as f64;
        self.apply_field_value(field, next);
    }

    fn apply_field_value(&mut self, field: NumericField, raw: f64) {
        let value = raw.max(field.min_value()).round();
        match field {
            NumericField::Hours => self.settings.interval_hours = value,
            NumericField::Minutes => self.settings.interval_minutes = value,
            NumericField::Seconds => self.settings.interval_seconds = value,
            NumericField::Milliseconds => self.settings.interval_milliseconds = value,
            NumericField::RandomOffsetMs => self.settings.random_offset_milliseconds = value,
            NumericField::RepeatCount => self.settings.repeat_count = value,
            NumericField::CursorX => self.settings.cursor_x = value,
            NumericField::CursorY => self.settings.cursor_y = value,
        }
        self.persist_settings();
    }

    pub fn start_location_pick(&mut self) {
        if self.is_picking_location || self.engine.is_running() {
            return;
        }
        self.is_picking_location = true;
        self.status_error = None;
        self.status_info = Some(self.strings().pick_location_tooltip.to_string());

        let cancel = Arc::new(AtomicBool::new(false));
        self.pick_cancel = Some(Arc::clone(&cancel));
        let backend = Arc::clone(&self.backend);
        let tx = self.event_tx.clone();

        std::thread::Builder::new()
            .name("location-picker".to_string())
            .spawn(move || {
                let result = backend.picker().pick_location(cancel);
                let _ = tx.send(UiEvent::LocationPicked(result));
            })
            .ok();
    }

    pub fn cancel_location_pick(&mut self) {
        if let Some(cancel) = &self.pick_cancel {
            cancel.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    pub fn set_hotkey(&mut self, key: &str) {
        match self.backend.hotkey().set_key(key) {
            Ok(()) => {
                self.settings.hotkey_key = key.to_string();
                self.hotkey_modal_open = false;
                self.status_error = None;
                self.persist_settings();
                self.start_hotkey_listener();
            }
            Err(err) => {
                self.status_error = Some(err.to_string());
            }
        }
    }

    pub fn toggle_start_stop(&mut self) {
        self.commit_active_field();

        if self.engine.is_running() {
            self.engine.request_stop();
            return;
        }

        if !self.settings.is_valid() {
            self.status_error = Some("Invalid click settings".to_string());
            return;
        }

        self.status_error = None;
        let cfg = self.settings.to_click_configuration();
        let tx = self.event_tx.clone();
        self.engine.start(cfg, move |event| {
            let _ = tx.send(UiEvent::Engine(event));
        });
    }

    pub fn start_stop_label(&self) -> String {
        let strings = self.strings();
        let prefix = if self.engine.is_running() {
            strings.stop_button_prefix
        } else {
            strings.start_button_prefix
        };
        format!("{prefix} ({})", self.settings.hotkey_key)
    }

    pub fn persist_settings(&mut self) {
        if let Err(err) = self.settings_service.save(self.settings.clone()) {
            self.status_error = Some(err.to_string());
        }
    }
}

struct BackendMouseAdapter {
    backend: Arc<dyn PlatformBackend>,
}

impl autoclicker_core::MouseBackend for BackendMouseAdapter {
    fn click(
        &self,
        button: MouseButton,
        click_type: MouseClickType,
        position: Option<Point>,
        cancel: &AtomicBool,
    ) -> Result<(), PlatformError> {
        self.backend.mouse().click(button, click_type, position, cancel)
    }

    fn cursor_position(&self) -> Result<Point, PlatformError> {
        self.backend.mouse().cursor_position()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use autoclicker_core::NoopPlatformBackend;

    #[test]
    fn controller_updates_language_theme_and_hotkey() {
        let backend = Arc::new(NoopPlatformBackend::new());
        let mut ctrl = AppController::new(backend);

        ctrl.set_language(AppLanguage::Vietnamese);
        assert_eq!(ctrl.strings().start_button_prefix, "Bắt đầu");

        ctrl.set_theme_mode(AppThemeMode::Dark);
        assert_eq!(ctrl.palette(false), ThemePalette::DARK);

        ctrl.set_hotkey("F8");
        assert_eq!(ctrl.start_stop_label(), "Bắt đầu (F8)");
    }

    #[test]
    fn controller_edits_and_steps_numeric_fields() {
        let backend = Arc::new(NoopPlatformBackend::new());
        let mut ctrl = AppController::new(backend);
        ctrl.settings = AppSettings::default();

        ctrl.begin_edit_field(NumericField::Milliseconds);
        ctrl.pop_field_char();
        ctrl.pop_field_char();
        ctrl.pop_field_char();
        ctrl.push_field_char('2');
        ctrl.push_field_char('5');
        ctrl.push_field_char('0');
        ctrl.commit_active_field();
        assert_eq!(ctrl.settings.interval_milliseconds, 250.0);

        ctrl.step_field(NumericField::RepeatCount, -5);
        assert_eq!(ctrl.settings.repeat_count, 1.0);

        ctrl.step_field(NumericField::CursorX, -2);
        assert_eq!(ctrl.settings.cursor_x, -20.0);
    }
}

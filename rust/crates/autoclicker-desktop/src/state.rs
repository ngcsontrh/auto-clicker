use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use autoclicker_core::{
    AppLanguage, AppSettings, AppThemeMode, AutoClickEngine, EngineEvent, LocalizationService,
    LocalizedStrings, MouseButton, MouseClickType, PlatformBackend, PlatformError, ResolvedTheme,
    SettingsService, ThemePalette,
};

#[cfg_attr(not(feature = "gpui-ui"), allow(dead_code))]
pub struct AppController {
    pub settings_service: SettingsService,
    pub settings: AppSettings,
    pub localization: LocalizationService,
    pub backend: Arc<dyn PlatformBackend>,
    pub engine: AutoClickEngine,
    pub is_running: bool,
    pub status_error: Option<String>,
    pub hotkey_modal_open: bool,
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

        Self {
            settings_service,
            settings,
            localization,
            backend,
            engine,
            is_running: false,
            status_error,
            hotkey_modal_open: false,
        }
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

    pub fn set_hotkey(&mut self, key: &str) {
        match self.backend.hotkey().set_key(key) {
            Ok(()) => {
                self.settings.hotkey_key = key.to_string();
                self.status_error = None;
                self.persist_settings();
            }
            Err(err) => {
                self.status_error = Some(err.to_string());
            }
        }
    }

    pub fn toggle_start_stop(&mut self) {
        if self.engine.is_running() {
            self.engine.request_stop();
            self.is_running = false;
            return;
        }

        if !self.settings.is_valid() {
            self.status_error = Some("Invalid click settings".to_string());
            return;
        }

        self.status_error = None;
        self.is_running = true;
        let cfg = self.settings.to_click_configuration();
        self.engine.start(cfg, |event| match event {
            EngineEvent::RunningChanged(_) => {}
            EngineEvent::Faulted(err) => {
                eprintln!("Auto-click engine faulted: {err}");
            }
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
        position: Option<autoclicker_core::Point>,
        cancel: &AtomicBool,
    ) -> Result<(), PlatformError> {
        self.backend.mouse().click(button, click_type, position, cancel)
    }

    fn cursor_position(&self) -> Result<autoclicker_core::Point, PlatformError> {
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
}

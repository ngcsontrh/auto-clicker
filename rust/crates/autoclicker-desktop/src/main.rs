#![cfg_attr(all(windows, feature = "gpui-ui"), windows_subsystem = "windows")]

mod state;
#[cfg(feature = "gpui-ui")]
mod ui;

use std::sync::Arc;

use autoclicker_core::PlatformBackend;
use state::AppController;

fn create_platform_backend() -> Arc<dyn PlatformBackend> {
    #[cfg(windows)]
    {
        Arc::new(autoclicker_platform_win32::Win32PlatformBackend::new())
    }
    #[cfg(target_os = "linux")]
    {
        Arc::new(autoclicker_platform_wayland::WaylandPlatformBackend::new())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Arc::new(autoclicker_core::NoopPlatformBackend::new())
    }
}

fn main() {
    let backend = create_platform_backend();
    let controller = AppController::new(backend);

    #[cfg(feature = "gpui-ui")]
    {
        ui::run_gpui_app(controller);
    }

    #[cfg(not(feature = "gpui-ui"))]
    {
        println!(
            "Auto Clicker (Rust) — backend: {}, hotkey: {}, language: {}",
            controller.backend.name(),
            controller.settings.hotkey_key,
            controller.settings.language
        );
        println!(
            "Note: built without feature `gpui-ui`. Install platform graphics deps and run with `--features gpui-ui`."
        );
    }
}

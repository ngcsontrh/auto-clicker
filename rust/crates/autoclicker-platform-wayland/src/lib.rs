pub mod capabilities;

pub use capabilities::{
    mouse_button_evdev_code, parse_function_key_evdev, HotkeyDriverKind, PointerDriverKind,
    WaylandCapabilities,
};

#[cfg(target_os = "linux")]
mod wayland_impl {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    use autoclicker_core::{
        is_valid_function_key, HotkeyBackend, LocationPickerBackend, MouseBackend, MouseButton,
        MouseClickType, PlatformBackend, PlatformError, Point, ProcessMemory, WindowHelper,
    };

    use crate::capabilities::{HotkeyDriverKind, PointerDriverKind, WaylandCapabilities};

    pub struct WaylandMouseBackend {
        caps: WaylandCapabilities,
    }

    impl MouseBackend for WaylandMouseBackend {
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

            match self.caps.preferred_pointer {
                PointerDriverKind::WlrVirtualPointer => Err(PlatformError::Unsupported(
                    "zwlr_virtual_pointer_manager_v1 driver requires enabling feature `wayland-wlr` with libwayland-dev installed".to_string(),
                )),
                PointerDriverKind::UInput => Err(PlatformError::Unsupported(
                    "uinput driver requires enabling feature `evdev-backend`".to_string(),
                )),
                PointerDriverKind::XdgRemoteDesktopPortal => Err(PlatformError::Unsupported(
                    "XDG RemoteDesktop portal driver requires enabling feature `portal`".to_string(),
                )),
                PointerDriverKind::Unavailable => Err(PlatformError::Unsupported(
                    "No Wayland pointer injection backend available (set WAYLAND_DISPLAY or grant /dev/uinput access)".to_string(),
                )),
            }
        }

        fn cursor_position(&self) -> Result<Point, PlatformError> {
            Err(PlatformError::Unsupported(
                "Wayland does not expose global cursor coordinates directly; use the layer-shell location picker".to_string(),
            ))
        }
    }

    pub struct WaylandLocationPicker {
        caps: WaylandCapabilities,
    }

    impl LocationPickerBackend for WaylandLocationPicker {
        fn pick_location(&self, cancel: Arc<AtomicBool>) -> Result<Point, PlatformError> {
            if cancel.load(Ordering::SeqCst) {
                return Err(PlatformError::Cancelled);
            }

            if !self.caps.is_wayland_session {
                return Err(PlatformError::Unsupported(
                    "Not running inside a Wayland session".to_string(),
                ));
            }

            Err(PlatformError::Unsupported(
                "Interactive Wayland location picker requires the fullscreen wlr-layer-shell overlay".to_string(),
            ))
        }
    }

    pub struct WaylandHotkeyBackend {
        caps: WaylandCapabilities,
        key: Mutex<String>,
    }

    impl HotkeyBackend for WaylandHotkeyBackend {
        fn current_key(&self) -> String {
            self.key
                .lock()
                .map(|k| k.clone())
                .unwrap_or_else(|_| "F6".to_string())
        }

        fn is_registered(&self) -> bool {
            false
        }

        fn start(&self, _on_pressed: Arc<dyn Fn() + Send + Sync>) -> Result<(), PlatformError> {
            match self.caps.preferred_hotkey {
                HotkeyDriverKind::XdgGlobalShortcutsPortal => Err(PlatformError::Unsupported(
                    "XDG GlobalShortcuts portal requires enabling feature `portal`".to_string(),
                )),
                HotkeyDriverKind::Evdev => Err(PlatformError::PermissionDenied(
                    "Global hotkeys on Wayland via evdev require enabling feature `evdev-backend` and read access to /dev/input/event*".to_string(),
                )),
                HotkeyDriverKind::Unavailable => Err(PlatformError::Unsupported(
                    "No Wayland global hotkey backend available".to_string(),
                )),
            }
        }

        fn set_key(&self, key: &str) -> Result<(), PlatformError> {
            if !is_valid_function_key(key) {
                return Err(PlatformError::InvalidHotkey(key.to_string()));
            }
            if let Ok(mut guard) = self.key.lock() {
                *guard = key.to_string();
            }
            Ok(())
        }

        fn stop(&self) {}
    }

    struct WaylandWindowHelper;
    impl WindowHelper for WaylandWindowHelper {}

    struct WaylandProcessMemory;
    impl ProcessMemory for WaylandProcessMemory {}

    pub struct WaylandPlatformBackend {
        mouse: WaylandMouseBackend,
        picker: WaylandLocationPicker,
        hotkey: WaylandHotkeyBackend,
        window_helper: WaylandWindowHelper,
        process_memory: WaylandProcessMemory,
    }

    impl WaylandPlatformBackend {
        pub fn new() -> Self {
            let caps = WaylandCapabilities::detect();
            Self {
                mouse: WaylandMouseBackend { caps: caps.clone() },
                picker: WaylandLocationPicker { caps: caps.clone() },
                hotkey: WaylandHotkeyBackend {
                    caps,
                    key: Mutex::new("F6".to_string()),
                },
                window_helper: WaylandWindowHelper,
                process_memory: WaylandProcessMemory,
            }
        }

        pub fn capabilities(&self) -> &WaylandCapabilities {
            &self.mouse.caps
        }
    }

    impl Default for WaylandPlatformBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl PlatformBackend for WaylandPlatformBackend {
        fn name(&self) -> &'static str {
            "wayland"
        }

        fn mouse(&self) -> &dyn MouseBackend {
            &self.mouse
        }

        fn picker(&self) -> &dyn LocationPickerBackend {
            &self.picker
        }

        fn hotkey(&self) -> &dyn HotkeyBackend {
            &self.hotkey
        }

        fn window_helper(&self) -> &dyn WindowHelper {
            &self.window_helper
        }

        fn process_memory(&self) -> &dyn ProcessMemory {
            &self.process_memory
        }
    }
}

#[cfg(target_os = "linux")]
pub use wayland_impl::WaylandPlatformBackend;

#[cfg(not(target_os = "linux"))]
pub use autoclicker_core::NoopPlatformBackend as WaylandPlatformBackend;

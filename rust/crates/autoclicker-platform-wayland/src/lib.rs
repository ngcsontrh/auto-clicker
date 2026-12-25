pub mod capabilities;

#[cfg(all(target_os = "linux", feature = "evdev-backend"))]
pub mod evdev_hotkey;
#[cfg(all(target_os = "linux", feature = "portal"))]
mod portal_common;
#[cfg(all(target_os = "linux", feature = "portal"))]
pub mod portal_hotkey;
#[cfg(all(target_os = "linux", feature = "portal"))]
pub mod portal_pointer;
#[cfg(all(target_os = "linux", feature = "evdev-backend"))]
pub mod uinput_pointer;
#[cfg(all(target_os = "linux", feature = "wayland-wlr"))]
pub mod wlr_picker;
#[cfg(all(target_os = "linux", feature = "wayland-wlr"))]
pub mod wlr_pointer;

pub use capabilities::{
    mouse_button_evdev_code, parse_function_key_evdev, parse_function_key_xdg_trigger,
    probe_evdev_read_access, probe_uinput_write_access, HotkeyDriverKind, PointerDriverKind,
    ScreenBounds, WaylandCapabilities, DEFAULT_BUTTON_HOLD_MS, DEFAULT_DOUBLE_CLICK_GAP_MS,
    EVDEV_KEY_ESC,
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

    #[allow(dead_code)]
    enum ActivePointerDriver {
        #[cfg(feature = "wayland-wlr")]
        Wlr(Box<crate::wlr_pointer::WlrVirtualPointerDriver>),
        #[cfg(feature = "evdev-backend")]
        UInput(crate::uinput_pointer::UInputPointerDriver),
        #[cfg(feature = "portal")]
        Portal(crate::portal_pointer::PortalRemoteDesktopDriver),
    }

    impl ActivePointerDriver {
        fn is_portal_without_stream(&self) -> bool {
            #[cfg(feature = "portal")]
            if let Self::Portal(driver) = self {
                return !driver.has_absolute_stream();
            }
            false
        }

        fn click(
            &mut self,
            button: MouseButton,
            click_type: MouseClickType,
            position: Option<Point>,
            cancel: &AtomicBool,
        ) -> Result<(), PlatformError> {
            match self {
                #[cfg(feature = "wayland-wlr")]
                Self::Wlr(driver) => driver.click(button, click_type, position, cancel),
                #[cfg(feature = "evdev-backend")]
                Self::UInput(driver) => driver.click(button, click_type, position, cancel),
                #[cfg(feature = "portal")]
                Self::Portal(driver) => driver.click(button, click_type, position, cancel),
                #[cfg(not(any(
                    feature = "wayland-wlr",
                    feature = "evdev-backend",
                    feature = "portal"
                )))]
                _ => {
                    let _ = (button, click_type, position, cancel);
                    Err(PlatformError::Unsupported(
                        "No Wayland pointer backend features are enabled".to_string(),
                    ))
                }
            }
        }
    }

    pub struct WaylandMouseBackend {
        caps: WaylandCapabilities,
        active: Mutex<Option<ActivePointerDriver>>,
    }

    impl WaylandMouseBackend {
        pub fn new(caps: WaylandCapabilities) -> Self {
            Self {
                caps,
                active: Mutex::new(None),
            }
        }

        fn candidate_order(&self) -> Vec<PointerDriverKind> {
            let mut order = Vec::with_capacity(3);
            if self.caps.preferred_pointer != PointerDriverKind::Unavailable {
                order.push(self.caps.preferred_pointer);
            }
            for kind in [
                PointerDriverKind::WlrVirtualPointer,
                PointerDriverKind::UInput,
                PointerDriverKind::XdgRemoteDesktopPortal,
            ] {
                if !order.contains(&kind) {
                    order.push(kind);
                }
            }
            order
        }

        fn connect_driver(
            &self,
            want_absolute: bool,
        ) -> Result<ActivePointerDriver, PlatformError> {
            let mut errors = Vec::new();

            for kind in self.candidate_order() {
                match kind {
                    PointerDriverKind::WlrVirtualPointer => {
                        #[cfg(feature = "wayland-wlr")]
                        {
                            if !self.caps.is_wayland_session {
                                continue;
                            }
                            match crate::wlr_pointer::WlrVirtualPointerDriver::connect_env() {
                                Ok(driver) => {
                                    return Ok(ActivePointerDriver::Wlr(Box::new(driver)))
                                }
                                Err(err) => errors.push(format!("wlr: {err}")),
                            }
                        }
                        #[cfg(not(feature = "wayland-wlr"))]
                        {
                            errors.push("wlr: feature `wayland-wlr` disabled".to_string());
                        }
                    }
                    PointerDriverKind::UInput => {
                        #[cfg(feature = "evdev-backend")]
                        {
                            #[cfg(feature = "wayland-wlr")]
                            let bounds = if self.caps.is_wayland_session {
                                crate::wlr_pointer::query_wayland_screen_bounds()
                            } else {
                                None
                            };
                            #[cfg(not(feature = "wayland-wlr"))]
                            let bounds = None;

                            match crate::uinput_pointer::UInputPointerDriver::open_kernel(bounds) {
                                Ok(driver) => return Ok(ActivePointerDriver::UInput(driver)),
                                Err(err) => errors.push(format!("uinput: {err}")),
                            }
                        }
                        #[cfg(not(feature = "evdev-backend"))]
                        {
                            errors.push("uinput: feature `evdev-backend` disabled".to_string());
                        }
                    }
                    PointerDriverKind::XdgRemoteDesktopPortal => {
                        #[cfg(feature = "portal")]
                        {
                            match crate::portal_pointer::PortalRemoteDesktopDriver::connect_session(
                                want_absolute,
                            ) {
                                Ok(driver) => return Ok(ActivePointerDriver::Portal(driver)),
                                Err(err) => errors.push(format!("portal: {err}")),
                            }
                        }
                        #[cfg(not(feature = "portal"))]
                        {
                            let _ = want_absolute;
                            errors.push("portal: feature `portal` disabled".to_string());
                        }
                    }
                    PointerDriverKind::Unavailable => {}
                }
            }

            let detail = if errors.is_empty() {
                "No Wayland pointer injection backend available (set WAYLAND_DISPLAY or grant /dev/uinput access)".to_string()
            } else {
                format!(
                    "No Wayland pointer injection backend succeeded ({})",
                    errors.join("; ")
                )
            };
            Err(PlatformError::Unsupported(detail))
        }
    }

    impl MouseBackend for WaylandMouseBackend {
        fn click(
            &self,
            button: MouseButton,
            click_type: MouseClickType,
            position: Option<Point>,
            cancel: &AtomicBool,
        ) -> Result<(), PlatformError> {
            if cancel.load(Ordering::SeqCst) {
                return Err(PlatformError::Cancelled);
            }

            let mut guard = self.active.lock().map_err(|_| {
                PlatformError::Os("Wayland mouse backend lock poisoned".to_string())
            })?;

            if position.is_some()
                && guard
                    .as_ref()
                    .is_some_and(ActivePointerDriver::is_portal_without_stream)
            {
                *guard = None;
            }

            if guard.is_none() {
                *guard = Some(self.connect_driver(position.is_some())?);
            }

            let result = guard
                .as_mut()
                .expect("pointer driver initialized")
                .click(button, click_type, position, cancel);

            // Drop broken connections so the next click attempt reconnects cleanly.
            if matches!(result, Err(PlatformError::Os(_))) {
                *guard = None;
            }
            result
        }

        fn cursor_position(&self) -> Result<Point, PlatformError> {
            Err(PlatformError::Unsupported(
                "Wayland does not expose global cursor coordinates directly; use the layer-shell location picker".to_string(),
            ))
        }
    }

    struct BusyGuard<'a>(&'a AtomicBool);

    impl Drop for BusyGuard<'_> {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }

    pub struct WaylandLocationPicker {
        caps: WaylandCapabilities,
        busy: AtomicBool,
    }

    impl WaylandLocationPicker {
        pub fn new(caps: WaylandCapabilities) -> Self {
            Self {
                caps,
                busy: AtomicBool::new(false),
            }
        }

        /// Runs a custom picker closure guarded by the same busy flag for integration testing.
        pub fn pick_with(
            &self,
            cancel: Arc<AtomicBool>,
            f: impl FnOnce(Arc<AtomicBool>) -> Result<Point, PlatformError>,
        ) -> Result<Point, PlatformError> {
            if cancel.load(Ordering::SeqCst) {
                return Err(PlatformError::Cancelled);
            }
            if self.busy.swap(true, Ordering::SeqCst) {
                return Err(PlatformError::PickerBusy);
            }
            let _guard = BusyGuard(&self.busy);
            f(cancel)
        }
    }

    impl LocationPickerBackend for WaylandLocationPicker {
        fn pick_location(&self, cancel: Arc<AtomicBool>) -> Result<Point, PlatformError> {
            if cancel.load(Ordering::SeqCst) {
                return Err(PlatformError::Cancelled);
            }
            if self.busy.swap(true, Ordering::SeqCst) {
                return Err(PlatformError::PickerBusy);
            }
            let _guard = BusyGuard(&self.busy);

            if !self.caps.is_wayland_session {
                return Err(PlatformError::Unsupported(
                    "Not running inside a Wayland session".to_string(),
                ));
            }

            #[cfg(feature = "wayland-wlr")]
            {
                crate::wlr_picker::pick_location_env(cancel)
            }
            #[cfg(not(feature = "wayland-wlr"))]
            {
                Err(PlatformError::Unsupported(
                    "Interactive Wayland location picker requires enabling feature `wayland-wlr`"
                        .to_string(),
                ))
            }
        }
    }

    #[allow(dead_code)]
    enum ActiveHotkeyDriver {
        #[cfg(feature = "portal")]
        Portal(crate::portal_hotkey::PortalHotkeyDriver),
        #[cfg(feature = "evdev-backend")]
        Evdev(crate::evdev_hotkey::EvdevHotkeyDriver),
    }

    impl ActiveHotkeyDriver {
        fn is_registered(&self) -> bool {
            match self {
                #[cfg(feature = "portal")]
                Self::Portal(driver) => driver.is_registered(),
                #[cfg(feature = "evdev-backend")]
                Self::Evdev(driver) => driver.is_registered(),
                #[cfg(not(any(feature = "portal", feature = "evdev-backend")))]
                _ => false,
            }
        }

        fn set_key(&self, key: &str) -> Result<(), PlatformError> {
            match self {
                #[cfg(feature = "portal")]
                Self::Portal(driver) => driver.set_key(key),
                #[cfg(feature = "evdev-backend")]
                Self::Evdev(driver) => driver.set_key(key),
                #[cfg(not(any(feature = "portal", feature = "evdev-backend")))]
                _ => {
                    let _ = key;
                    Ok(())
                }
            }
        }

        fn stop(&self) {
            match self {
                #[cfg(feature = "portal")]
                Self::Portal(driver) => driver.stop(),
                #[cfg(feature = "evdev-backend")]
                Self::Evdev(driver) => driver.stop(),
                #[cfg(not(any(feature = "portal", feature = "evdev-backend")))]
                _ => {}
            }
        }
    }

    pub struct WaylandHotkeyBackend {
        caps: WaylandCapabilities,
        key: Mutex<String>,
        active: Mutex<Option<ActiveHotkeyDriver>>,
    }

    impl WaylandHotkeyBackend {
        pub fn new(caps: WaylandCapabilities) -> Self {
            Self {
                caps,
                key: Mutex::new("F6".to_string()),
                active: Mutex::new(None),
            }
        }

        fn candidate_order(&self) -> Vec<HotkeyDriverKind> {
            let mut order = Vec::with_capacity(2);
            if self.caps.preferred_hotkey != HotkeyDriverKind::Unavailable {
                order.push(self.caps.preferred_hotkey);
            }
            for kind in [
                HotkeyDriverKind::XdgGlobalShortcutsPortal,
                HotkeyDriverKind::Evdev,
            ] {
                if !order.contains(&kind) {
                    order.push(kind);
                }
            }
            order
        }
    }

    impl HotkeyBackend for WaylandHotkeyBackend {
        fn current_key(&self) -> String {
            self.key
                .lock()
                .map(|k| k.clone())
                .unwrap_or_else(|_| "F6".to_string())
        }

        fn is_registered(&self) -> bool {
            self.active
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(ActiveHotkeyDriver::is_registered))
                .unwrap_or(false)
        }

        fn start(&self, on_pressed: Arc<dyn Fn() + Send + Sync>) -> Result<(), PlatformError> {
            self.stop();

            let key = self.current_key();
            let mut errors = Vec::new();
            let mut saw_permission_denied = false;

            for kind in self.candidate_order() {
                match kind {
                    HotkeyDriverKind::XdgGlobalShortcutsPortal => {
                        #[cfg(feature = "portal")]
                        {
                            let driver = crate::portal_hotkey::PortalHotkeyDriver::new();
                            driver.set_key(&key)?;
                            match driver.start(Arc::clone(&on_pressed)) {
                                Ok(()) => {
                                    if let Ok(mut slot) = self.active.lock() {
                                        *slot = Some(ActiveHotkeyDriver::Portal(driver));
                                    }
                                    return Ok(());
                                }
                                Err(err) => {
                                    if matches!(err, PlatformError::PermissionDenied(_)) {
                                        saw_permission_denied = true;
                                    }
                                    errors.push(format!("portal: {err}"));
                                }
                            }
                        }
                        #[cfg(not(feature = "portal"))]
                        {
                            errors.push("portal: feature `portal` disabled".to_string());
                        }
                    }
                    HotkeyDriverKind::Evdev => {
                        #[cfg(feature = "evdev-backend")]
                        {
                            let driver = crate::evdev_hotkey::EvdevHotkeyDriver::new();
                            driver.set_key(&key)?;
                            match driver.start_system(Arc::clone(&on_pressed)) {
                                Ok(()) => {
                                    if let Ok(mut slot) = self.active.lock() {
                                        *slot = Some(ActiveHotkeyDriver::Evdev(driver));
                                    }
                                    return Ok(());
                                }
                                Err(err) => {
                                    if matches!(err, PlatformError::PermissionDenied(_)) {
                                        saw_permission_denied = true;
                                    }
                                    errors.push(format!("evdev: {err}"));
                                }
                            }
                        }
                        #[cfg(not(feature = "evdev-backend"))]
                        {
                            errors.push("evdev: feature `evdev-backend` disabled".to_string());
                        }
                    }
                    HotkeyDriverKind::Unavailable => {}
                }
            }

            let detail = if errors.is_empty() {
                "No Wayland global hotkey backend available".to_string()
            } else {
                format!(
                    "No Wayland global hotkey backend succeeded ({})",
                    errors.join("; ")
                )
            };

            if saw_permission_denied {
                Err(PlatformError::PermissionDenied(detail))
            } else {
                Err(PlatformError::Unsupported(detail))
            }
        }

        fn set_key(&self, key: &str) -> Result<(), PlatformError> {
            if !is_valid_function_key(key) {
                return Err(PlatformError::InvalidHotkey(key.to_string()));
            }
            if let Ok(mut guard) = self.key.lock() {
                *guard = key.to_string();
            }
            if let Ok(guard) = self.active.lock() {
                if let Some(driver) = guard.as_ref() {
                    driver.set_key(key)?;
                }
            }
            Ok(())
        }

        fn stop(&self) {
            if let Ok(mut guard) = self.active.lock() {
                if let Some(driver) = guard.take() {
                    driver.stop();
                }
            }
        }
    }

    impl Drop for WaylandHotkeyBackend {
        fn drop(&mut self) {
            self.stop();
        }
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
                mouse: WaylandMouseBackend::new(caps.clone()),
                picker: WaylandLocationPicker::new(caps.clone()),
                hotkey: WaylandHotkeyBackend::new(caps),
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
pub use wayland_impl::{
    WaylandHotkeyBackend, WaylandLocationPicker, WaylandMouseBackend, WaylandPlatformBackend,
};

#[cfg(not(target_os = "linux"))]
pub use autoclicker_core::NoopPlatformBackend as WaylandPlatformBackend;

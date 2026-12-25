pub mod coords;

#[cfg(windows)]
mod dpi;
#[cfg(windows)]
mod hotkey;
#[cfg(windows)]
mod memory;
#[cfg(windows)]
mod mouse;
#[cfg(windows)]
mod picker;

#[cfg(windows)]
mod win32_impl {
    use autoclicker_core::{
        HotkeyBackend, LocationPickerBackend, MouseBackend, PlatformBackend, ProcessMemory,
        WindowHelper,
    };

    use crate::{dpi::Win32WindowHelper, hotkey::Win32HotkeyBackend, memory::Win32ProcessMemory, mouse::Win32MouseBackend, picker::Win32LocationPicker};

    pub struct Win32PlatformBackend {
        mouse: Win32MouseBackend,
        picker: Win32LocationPicker,
        hotkey: Win32HotkeyBackend,
        window_helper: Win32WindowHelper,
        process_memory: Win32ProcessMemory,
    }

    impl Win32PlatformBackend {
        pub fn new() -> Self {
            Self {
                mouse: Win32MouseBackend::default(),
                picker: Win32LocationPicker::default(),
                hotkey: Win32HotkeyBackend::new(),
                window_helper: Win32WindowHelper::default(),
                process_memory: Win32ProcessMemory,
            }
        }
    }

    impl Default for Win32PlatformBackend {
        fn default() -> Self {
            Self::new()
        }
    }

    impl PlatformBackend for Win32PlatformBackend {
        fn name(&self) -> &'static str {
            "win32"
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

#[cfg(windows)]
pub use win32_impl::Win32PlatformBackend;

#[cfg(not(windows))]
pub use autoclicker_core::NoopPlatformBackend as Win32PlatformBackend;

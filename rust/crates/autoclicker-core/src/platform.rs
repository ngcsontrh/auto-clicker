use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use thiserror::Error;

use crate::models::{is_valid_function_key, MouseButton, MouseClickType, Point};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PlatformError {
    #[error("This operation is not supported on the current platform: {0}")]
    Unsupported(String),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("Operation cancelled")]
    Cancelled,
    #[error("A location pick is already in progress")]
    PickerBusy,
    #[error("Invalid hotkey '{0}'. Expected F1 through F12.")]
    InvalidHotkey(String),
    #[error("OS error: {0}")]
    Os(String),
}

pub trait MouseBackend: Send + Sync {
    fn click(
        &self,
        button: MouseButton,
        click_type: MouseClickType,
        position: Option<Point>,
        cancel: &AtomicBool,
    ) -> Result<(), PlatformError>;

    fn cursor_position(&self) -> Result<Point, PlatformError>;
}

pub trait LocationPickerBackend: Send + Sync {
    fn pick_location(&self, cancel: Arc<AtomicBool>) -> Result<Point, PlatformError>;
}

pub trait HotkeyBackend: Send + Sync {
    fn current_key(&self) -> String;
    fn is_registered(&self) -> bool;
    fn start(
        &self,
        on_pressed: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<(), PlatformError>;
    fn set_key(&self, key: &str) -> Result<(), PlatformError>;
    fn stop(&self);
}

pub trait WindowHelper: Send + Sync {
    fn scale_factor(&self) -> f64 {
        1.0
    }
}

pub trait ProcessMemory: Send + Sync {
    fn trim_working_set(&self) -> bool {
        false
    }
}

pub trait PlatformBackend: Send + Sync {
    fn name(&self) -> &'static str;
    fn mouse(&self) -> &dyn MouseBackend;
    fn picker(&self) -> &dyn LocationPickerBackend;
    fn hotkey(&self) -> &dyn HotkeyBackend;
    fn window_helper(&self) -> &dyn WindowHelper;
    fn process_memory(&self) -> &dyn ProcessMemory;
}

/// Safe fallback backend used in headless tests or unsupported environments.
#[derive(Debug, Default)]
pub struct NoopPlatformBackend {
    key: std::sync::Mutex<String>,
}

impl NoopPlatformBackend {
    pub fn new() -> Self {
        Self {
            key: std::sync::Mutex::new("F6".to_string()),
        }
    }
}

impl MouseBackend for NoopPlatformBackend {
    fn click(
        &self,
        _button: MouseButton,
        _click_type: MouseClickType,
        _position: Option<Point>,
        _cancel: &AtomicBool,
    ) -> Result<(), PlatformError> {
        Err(PlatformError::Unsupported(
            "No native mouse injection backend is active".to_string(),
        ))
    }

    fn cursor_position(&self) -> Result<Point, PlatformError> {
        Ok(Point::new(0, 0))
    }
}

impl LocationPickerBackend for NoopPlatformBackend {
    fn pick_location(&self, cancel: Arc<AtomicBool>) -> Result<Point, PlatformError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(PlatformError::Cancelled);
        }
        Err(PlatformError::Unsupported(
            "No native location picker backend is active".to_string(),
        ))
    }
}

impl HotkeyBackend for NoopPlatformBackend {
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
        Err(PlatformError::Unsupported(
            "No native global hotkey backend is active".to_string(),
        ))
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

impl WindowHelper for NoopPlatformBackend {}
impl ProcessMemory for NoopPlatformBackend {}

impl PlatformBackend for NoopPlatformBackend {
    fn name(&self) -> &'static str {
        "noop"
    }

    fn mouse(&self) -> &dyn MouseBackend {
        self
    }

    fn picker(&self) -> &dyn LocationPickerBackend {
        self
    }

    fn hotkey(&self) -> &dyn HotkeyBackend {
        self
    }

    fn window_helper(&self) -> &dyn WindowHelper {
        self
    }

    fn process_memory(&self) -> &dyn ProcessMemory {
        self
    }
}

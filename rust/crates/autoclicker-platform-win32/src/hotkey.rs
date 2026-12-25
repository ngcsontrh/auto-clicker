use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use autoclicker_core::{is_valid_function_key, HotkeyBackend, PlatformError};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE, WM_HOTKEY,
};

use crate::coords::parse_function_key_vk;

const START_STOP_HOTKEY_ID: i32 = 1;

pub struct Win32HotkeyBackend {
    key: Mutex<String>,
    registered: AtomicBool,
    stop_flag: Arc<AtomicBool>,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}

impl Win32HotkeyBackend {
    pub fn new() -> Self {
        Self {
            key: Mutex::new("F6".to_string()),
            registered: AtomicBool::new(false),
            stop_flag: Arc::new(AtomicBool::new(false)),
            worker: Mutex::new(None),
        }
    }
}

impl Default for Win32HotkeyBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl HotkeyBackend for Win32HotkeyBackend {
    fn current_key(&self) -> String {
        self.key
            .lock()
            .map(|k| k.clone())
            .unwrap_or_else(|_| "F6".to_string())
    }

    fn is_registered(&self) -> bool {
        self.registered.load(Ordering::SeqCst)
    }

    fn start(&self, on_pressed: Arc<dyn Fn() + Send + Sync>) -> Result<(), PlatformError> {
        self.stop();

        let key = self.current_key();
        let vk = parse_function_key_vk(&key)
            .ok_or_else(|| PlatformError::InvalidHotkey(key.clone()))?;

        self.stop_flag.store(false, Ordering::SeqCst);
        let stop_flag = Arc::clone(&self.stop_flag);
        let (init_tx, init_rx) = std::sync::mpsc::channel();

        let handle = thread::Builder::new()
            .name("win32-hotkey-loop".to_string())
            .spawn(move || unsafe {
                if let Err(err) = RegisterHotKey(None, START_STOP_HOTKEY_ID, MOD_NOREPEAT, vk) {
                    let _ = init_tx.send(Err(PlatformError::Os(format!(
                        "Could not register {key} as a global hotkey: {err}"
                    ))));
                    return;
                }
                let _ = init_tx.send(Ok(()));

                let mut msg = MSG::default();
                while !stop_flag.load(Ordering::SeqCst) {
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        if msg.message == WM_HOTKEY && msg.wParam.0 as i32 == START_STOP_HOTKEY_ID {
                            on_pressed();
                        }
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    thread::sleep(std::time::Duration::from_millis(10));
                }

                let _ = UnregisterHotKey(None, START_STOP_HOTKEY_ID);
            })
            .map_err(|e| PlatformError::Os(format!("Failed to spawn hotkey thread: {e}")))?;

        match init_rx.recv() {
            Ok(Ok(())) => {
                self.registered.store(true, Ordering::SeqCst);
                if let Ok(mut slot) = self.worker.lock() {
                    *slot = Some(handle);
                }
                Ok(())
            }
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err(PlatformError::Os(
                    "Hotkey thread terminated unexpectedly".to_string(),
                ))
            }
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

    fn stop(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.registered.store(false, Ordering::SeqCst);
        if let Ok(mut slot) = self.worker.lock() {
            if let Some(handle) = slot.take() {
                let _ = handle.join();
            }
        }
    }
}

impl Drop for Win32HotkeyBackend {
    fn drop(&mut self) {
        self.stop();
    }
}

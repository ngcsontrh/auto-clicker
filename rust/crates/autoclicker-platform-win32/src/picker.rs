use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};

use autoclicker_core::{LocationPickerBackend, PlatformError, Point};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, PeekMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, PM_REMOVE,
    WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_SYSKEYDOWN,
};

struct PickerState {
    tx: mpsc::Sender<Result<Point, PlatformError>>,
    suppress_up: AtomicBool,
}

static ACTIVE_PICKER: OnceLock<Mutex<Option<PickerState>>> = OnceLock::new();

fn state_slot() -> &'static Mutex<Option<PickerState>> {
    ACTIVE_PICKER.get_or_init(|| Mutex::new(None))
}

unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let msg = wparam.0 as u32;
        if let Ok(slot) = state_slot().try_lock() {
            if let Some(state) = slot.as_ref() {
                if msg == WM_LBUTTONDOWN {
                    state.suppress_up.store(true, Ordering::SeqCst);
                    return LRESULT(1);
                } else if msg == WM_LBUTTONUP && state.suppress_up.swap(false, Ordering::SeqCst) {
                    let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
                    let _ = state.tx.send(Ok(Point::new(info.pt.x, info.pt.y)));
                    return LRESULT(1);
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn keyboard_hook_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code == HC_ACTION as i32 {
        let msg = wparam.0 as u32;
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            if info.vkCode == VK_ESCAPE.0 as u32 {
                if let Ok(slot) = state_slot().try_lock() {
                    if let Some(state) = slot.as_ref() {
                        let _ = state.tx.send(Err(PlatformError::Cancelled));
                        return LRESULT(1);
                    }
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

#[derive(Default)]
pub struct Win32LocationPicker {
    busy: AtomicBool,
}

impl LocationPickerBackend for Win32LocationPicker {
    fn pick_location(&self, cancel: Arc<AtomicBool>) -> Result<Point, PlatformError> {
        if self.busy.swap(true, Ordering::SeqCst) {
            return Err(PlatformError::PickerBusy);
        }

        let (tx, rx) = mpsc::channel();
        if let Ok(mut slot) = state_slot().lock() {
            *slot = Some(PickerState {
                tx,
                suppress_up: AtomicBool::new(false),
            });
        }

        let result = unsafe {
            let mouse_hook: HHOOK = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), None, 0)
                .map_err(|e| PlatformError::Os(format!("SetWindowsHookExW(mouse) failed: {e}")))?;
            let kb_hook: HHOOK =
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook_proc), None, 0).map_err(
                    |e| {
                        let _ = UnhookWindowsHookEx(mouse_hook);
                        PlatformError::Os(format!("SetWindowsHookExW(keyboard) failed: {e}"))
                    },
                )?;

            let mut msg = MSG::default();
            let picked = loop {
                if cancel.load(Ordering::SeqCst) {
                    break Err(PlatformError::Cancelled);
                }
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if let Ok(res) = rx.recv_timeout(std::time::Duration::from_millis(16)) {
                    break res;
                }
            };

            let _ = UnhookWindowsHookEx(kb_hook);
            let _ = UnhookWindowsHookEx(mouse_hook);
            picked
        };

        if let Ok(mut slot) = state_slot().lock() {
            *slot = None;
        }
        self.busy.store(false, Ordering::SeqCst);
        result
    }
}

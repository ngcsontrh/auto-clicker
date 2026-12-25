use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use autoclicker_core::{MouseBackend, MouseButton, MouseClickType, PlatformError, Point};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT,
    MOUSE_EVENT_FLAGS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SetCursorPos, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

use crate::coords::{
    normalize_absolute_coordinates, DEFAULT_BUTTON_HOLD_MS, DEFAULT_DOUBLE_CLICK_GAP_MS,
};

pub struct Win32MouseBackend {
    button_hold: Duration,
    double_click_gap: Duration,
}

impl Default for Win32MouseBackend {
    fn default() -> Self {
        Self {
            button_hold: Duration::from_millis(DEFAULT_BUTTON_HOLD_MS),
            double_click_gap: Duration::from_millis(DEFAULT_DOUBLE_CLICK_GAP_MS),
        }
    }
}

impl Win32MouseBackend {
    fn send_mouse_input(dx: i32, dy: i32, flags: MOUSE_EVENT_FLAGS) -> Result<(), PlatformError> {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };

        let sent = unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
        if sent == 1 {
            Ok(())
        } else {
            Err(PlatformError::Os(
                "Windows did not accept the mouse input event".to_string(),
            ))
        }
    }

    fn move_cursor_to(target: Point) -> Result<(), PlatformError> {
        unsafe {
            SetCursorPos(target.x, target.y)
                .map_err(|e| PlatformError::Os(format!("SetCursorPos failed: {e}")))?;

            let virtual_left = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let virtual_top = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let virtual_width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let virtual_height = GetSystemMetrics(SM_CYVIRTUALSCREEN);

            if virtual_width > 0 && virtual_height > 0 {
                let (dx, dy) = normalize_absolute_coordinates(
                    target,
                    virtual_left,
                    virtual_top,
                    virtual_width,
                    virtual_height,
                );
                Self::send_mouse_input(
                    dx,
                    dy,
                    MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                )?;
            }
        }
        Ok(())
    }

    fn button_flags(button: MouseButton) -> (MOUSE_EVENT_FLAGS, MOUSE_EVENT_FLAGS) {
        match button {
            MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
            MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
            MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
        }
    }
}

impl MouseBackend for Win32MouseBackend {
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

        if let Some(target) = position {
            Self::move_cursor_to(target)?;
        }

        let (down_flag, up_flag) = Self::button_flags(button);
        let click_count = click_type.click_count();

        for idx in 0..click_count {
            if cancel.load(Ordering::SeqCst) {
                return Err(PlatformError::Cancelled);
            }

            Self::send_mouse_input(0, 0, down_flag)?;
            if !self.button_hold.is_zero() {
                thread::sleep(self.button_hold);
            }
            // Always send release even if cancelled so the button is never stuck down.
            Self::send_mouse_input(0, 0, up_flag)?;

            if idx + 1 < click_count && !self.double_click_gap.is_zero() {
                thread::sleep(self.double_click_gap);
            }
        }

        Ok(())
    }

    fn cursor_position(&self) -> Result<Point, PlatformError> {
        let mut pt = POINT::default();
        unsafe {
            GetCursorPos(&mut pt)
                .map_err(|e| PlatformError::Os(format!("GetCursorPos failed: {e}")))?;
        }
        Ok(Point::new(pt.x, pt.y))
    }
}

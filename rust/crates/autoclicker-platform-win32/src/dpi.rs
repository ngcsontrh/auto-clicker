use autoclicker_core::WindowHelper;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::HiDpi::GetDpiForWindow;

#[derive(Default)]
pub struct Win32WindowHelper {
    hwnd: Option<isize>,
}

impl Win32WindowHelper {
    pub fn with_hwnd(hwnd: isize) -> Self {
        Self { hwnd: Some(hwnd) }
    }
}

impl WindowHelper for Win32WindowHelper {
    fn scale_factor(&self) -> f64 {
        let Some(raw) = self.hwnd else {
            return 1.0;
        };
        let dpi = unsafe { GetDpiForWindow(HWND(raw as *mut _)) };
        if dpi > 0 {
            dpi as f64 / 96.0
        } else {
            1.0
        }
    }
}

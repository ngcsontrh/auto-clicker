use autoclicker_core::WindowHelper;

/// Windows DPI helper. GPUI handles per-monitor window DPI scaling natively.
#[derive(Default)]
pub struct Win32WindowHelper;

impl WindowHelper for Win32WindowHelper {}

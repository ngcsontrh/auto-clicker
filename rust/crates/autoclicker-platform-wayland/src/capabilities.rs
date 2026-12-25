//! Wayland compositor capability detection and protocol selection.

use std::fs::OpenOptions;
use std::path::Path;

use autoclicker_core::Point;

pub const DEFAULT_BUTTON_HOLD_MS: u64 = 25;
pub const DEFAULT_DOUBLE_CLICK_GAP_MS: u64 = 25;
pub const EVDEV_KEY_ESC: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl ScreenBounds {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn union(self, other: Self) -> Self {
        let min_x = self.x.min(other.x);
        let min_y = self.y.min(other.y);
        let max_x = self
            .x
            .saturating_add(self.width.max(0))
            .max(other.x.saturating_add(other.width.max(0)));
        let max_y = self
            .y
            .saturating_add(self.height.max(0))
            .max(other.y.saturating_add(other.height.max(0)));
        Self {
            x: min_x,
            y: min_y,
            width: max_x.saturating_sub(min_x),
            height: max_y.saturating_sub(min_y),
        }
    }

    /// Normalizes a point into the `[0, 65535]` range used by absolute `uinput` devices.
    pub fn normalize_to_u16_range(self, point: Point) -> (i32, i32) {
        (
            normalize_axis(point.x, self.x, self.width),
            normalize_axis(point.y, self.y, self.height),
        )
    }

    /// Converts a global point to `(x, y, x_extent, y_extent)` for `zwlr_virtual_pointer_v1`.
    pub fn relative_u32(self, point: Point) -> (u32, u32, u32, u32) {
        let x_extent = self.width.max(1) as u32;
        let y_extent = self.height.max(1) as u32;
        let rel_x =
            (point.x as i64 - self.x as i64).clamp(0, x_extent.saturating_sub(1) as i64) as u32;
        let rel_y =
            (point.y as i64 - self.y as i64).clamp(0, y_extent.saturating_sub(1) as i64) as u32;
        (rel_x, rel_y, x_extent, y_extent)
    }
}

fn normalize_axis(coordinate: i32, origin: i32, size: i32) -> i32 {
    if size <= 0 {
        return 0;
    }

    let normalized =
        (((coordinate as i64 - origin as i64) as f64 + 0.5) * 65_536.0 / size as f64).floor();
    normalized.clamp(0.0, 65_535.0) as i32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerDriverKind {
    /// wlroots compositors (Sway, Hyprland, River, Niri, etc.) via `zwlr_virtual_pointer_manager_v1`.
    WlrVirtualPointer,
    /// Kernel-level virtual mouse via `/dev/uinput` (works on any compositor when permitted).
    UInput,
    /// XDG Desktop Portal `RemoteDesktop` (GNOME, KDE Plasma).
    XdgRemoteDesktopPortal,
    /// No input injection driver available in current environment.
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyDriverKind {
    /// XDG Desktop Portal `GlobalShortcuts`.
    XdgGlobalShortcutsPortal,
    /// Direct `/dev/input/event*` reading via `evdev` (requires `input` group / read access).
    Evdev,
    /// No global hotkey driver available.
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaylandCapabilities {
    pub is_wayland_session: bool,
    pub wayland_display: Option<String>,
    pub desktop_env: Option<String>,
    pub has_uinput_access: bool,
    pub has_evdev_access: bool,
    pub preferred_pointer: PointerDriverKind,
    pub preferred_hotkey: HotkeyDriverKind,
}

pub fn probe_uinput_write_access(uinput_path: &Path) -> bool {
    uinput_path.exists() && OpenOptions::new().write(true).open(uinput_path).is_ok()
}

pub fn probe_evdev_read_access(input_dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(input_dir) else {
        return false;
    };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        if !name_str.starts_with("event") {
            continue;
        }
        if OpenOptions::new().read(true).open(entry.path()).is_ok() {
            return true;
        }
    }

    false
}

impl WaylandCapabilities {
    pub fn detect() -> Self {
        let wayland_display = std::env::var("WAYLAND_DISPLAY")
            .ok()
            .filter(|s| !s.is_empty());
        let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let desktop_env = std::env::var("XDG_CURRENT_DESKTOP")
            .ok()
            .filter(|s| !s.is_empty());
        let is_wayland_session =
            wayland_display.is_some() || session_type.eq_ignore_ascii_case("wayland");

        let has_uinput_access = probe_uinput_write_access(Path::new("/dev/uinput"));
        let has_evdev_access = probe_evdev_read_access(Path::new("/dev/input"));

        let preferred_pointer = select_pointer_driver(
            is_wayland_session,
            desktop_env.as_deref(),
            has_uinput_access,
        );
        let preferred_hotkey =
            select_hotkey_driver(is_wayland_session, desktop_env.as_deref(), has_evdev_access);

        Self {
            is_wayland_session,
            wayland_display,
            desktop_env,
            has_uinput_access,
            has_evdev_access,
            preferred_pointer,
            preferred_hotkey,
        }
    }
}

pub fn select_pointer_driver(
    is_wayland: bool,
    desktop_env: Option<&str>,
    has_uinput_access: bool,
) -> PointerDriverKind {
    if !is_wayland {
        return PointerDriverKind::Unavailable;
    }

    let de = desktop_env.unwrap_or("").to_ascii_lowercase();
    if is_wlroots_compositor(&de) {
        return PointerDriverKind::WlrVirtualPointer;
    }
    if has_uinput_access {
        return PointerDriverKind::UInput;
    }
    if de.contains("gnome") || de.contains("kde") || de.contains("plasma") {
        return PointerDriverKind::XdgRemoteDesktopPortal;
    }
    PointerDriverKind::Unavailable
}

pub fn select_hotkey_driver(
    is_wayland: bool,
    desktop_env: Option<&str>,
    has_evdev_access: bool,
) -> HotkeyDriverKind {
    if !is_wayland {
        return HotkeyDriverKind::Unavailable;
    }

    let de = desktop_env.unwrap_or("").to_ascii_lowercase();
    if de.contains("kde")
        || de.contains("plasma")
        || de.contains("hyprland")
        || de.contains("gnome")
    {
        return HotkeyDriverKind::XdgGlobalShortcutsPortal;
    }
    if has_evdev_access {
        return HotkeyDriverKind::Evdev;
    }
    HotkeyDriverKind::Unavailable
}

fn is_wlroots_compositor(de_lower: &str) -> bool {
    de_lower.contains("sway")
        || de_lower.contains("hyprland")
        || de_lower.contains("river")
        || de_lower.contains("labwc")
        || de_lower.contains("niri")
        || de_lower.contains("wayfire")
        || de_lower.contains("cage")
        || de_lower.contains("wlroots")
}

/// Converts `"F1"`..=`"F12"` to Linux `evdev` keycodes (`KEY_F1` = 59 .. `KEY_F12` = 88).
pub fn parse_function_key_evdev(key: &str) -> Option<u16> {
    let number: u16 = key.strip_prefix('F')?.parse().ok()?;
    match number {
        1..=10 => Some(59 + number - 1),
        11 => Some(87),
        12 => Some(88),
        _ => None,
    }
}

/// Converts `"F1"`..=`"F12"` to static XDG shortcut trigger strings.
pub fn parse_function_key_xdg_trigger(key: &str) -> Option<&'static str> {
    match key {
        "F1" => Some("F1"),
        "F2" => Some("F2"),
        "F3" => Some("F3"),
        "F4" => Some("F4"),
        "F5" => Some("F5"),
        "F6" => Some("F6"),
        "F7" => Some("F7"),
        "F8" => Some("F8"),
        "F9" => Some("F9"),
        "F10" => Some("F10"),
        "F11" => Some("F11"),
        "F12" => Some("F12"),
        _ => None,
    }
}

/// Maps `MouseButton` to Linux `evdev` button codes (`BTN_LEFT`/`BTN_RIGHT`/`BTN_MIDDLE`).
pub const fn mouse_button_evdev_code(button: autoclicker_core::MouseButton) -> u16 {
    match button {
        autoclicker_core::MouseButton::Left => 0x110, // BTN_LEFT
        autoclicker_core::MouseButton::Right => 0x111, // BTN_RIGHT
        autoclicker_core::MouseButton::Middle => 0x112, // BTN_MIDDLE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use autoclicker_core::MouseButton;

    #[test]
    fn selects_driver_by_compositor() {
        assert_eq!(
            select_pointer_driver(true, Some("Hyprland"), false),
            PointerDriverKind::WlrVirtualPointer
        );
        assert_eq!(
            select_pointer_driver(true, Some("sway"), true),
            PointerDriverKind::WlrVirtualPointer
        );
        assert_eq!(
            select_pointer_driver(true, Some("wayfire"), false),
            PointerDriverKind::WlrVirtualPointer
        );
        assert_eq!(
            select_pointer_driver(true, Some("cage"), false),
            PointerDriverKind::WlrVirtualPointer
        );
        assert_eq!(
            select_pointer_driver(true, Some("wlroots"), false),
            PointerDriverKind::WlrVirtualPointer
        );
        assert_eq!(
            select_pointer_driver(true, Some("GNOME"), false),
            PointerDriverKind::XdgRemoteDesktopPortal
        );
        assert_eq!(
            select_pointer_driver(true, Some("GNOME"), true),
            PointerDriverKind::UInput
        );
        assert_eq!(
            select_pointer_driver(false, Some("sway"), true),
            PointerDriverKind::Unavailable
        );
    }

    #[test]
    fn selects_hotkey_driver_by_compositor() {
        assert_eq!(
            select_hotkey_driver(true, Some("KDE"), false),
            HotkeyDriverKind::XdgGlobalShortcutsPortal
        );
        assert_eq!(
            select_hotkey_driver(true, Some("sway"), true),
            HotkeyDriverKind::Evdev
        );
        assert_eq!(
            select_hotkey_driver(true, Some("sway"), false),
            HotkeyDriverKind::Unavailable
        );
    }

    #[test]
    fn maps_function_keys_and_mouse_buttons_to_evdev() {
        assert_eq!(parse_function_key_evdev("F1"), Some(59));
        assert_eq!(parse_function_key_evdev("F6"), Some(64));
        assert_eq!(parse_function_key_evdev("F10"), Some(68));
        assert_eq!(parse_function_key_evdev("F11"), Some(87));
        assert_eq!(parse_function_key_evdev("F12"), Some(88));
        assert_eq!(parse_function_key_evdev("F13"), None);

        assert_eq!(mouse_button_evdev_code(MouseButton::Left), 0x110);
        assert_eq!(mouse_button_evdev_code(MouseButton::Right), 0x111);
        assert_eq!(mouse_button_evdev_code(MouseButton::Middle), 0x112);

        assert_eq!(parse_function_key_xdg_trigger("F1"), Some("F1"));
        assert_eq!(parse_function_key_xdg_trigger("F6"), Some("F6"));
        assert_eq!(parse_function_key_xdg_trigger("F12"), Some("F12"));
        assert_eq!(parse_function_key_xdg_trigger("F13"), None);
        assert_eq!(parse_function_key_xdg_trigger("Ctrl+F6"), None);
    }

    #[test]
    fn normalizes_and_unions_screen_bounds() {
        let single = ScreenBounds::new(0, 0, 1920, 1080);
        assert_eq!(single.normalize_to_u16_range(Point::new(0, 0)), (17, 30));
        assert_eq!(
            single.normalize_to_u16_range(Point::new(1919, 1079)),
            (65_518, 65_505)
        );
        assert_eq!(
            single.relative_u32(Point::new(100, 200)),
            (100, 200, 1920, 1080)
        );
        assert_eq!(
            single.relative_u32(Point::new(-5, 9999)),
            (0, 1079, 1920, 1080)
        );

        let left = ScreenBounds::new(-1920, 0, 1920, 1080);
        let combined = left.union(single);
        assert_eq!(combined, ScreenBounds::new(-1920, 0, 3840, 1080));
        assert_eq!(
            combined.normalize_to_u16_range(Point::new(-1920, 0)),
            (8, 30)
        );
        assert_eq!(
            combined.relative_u32(Point::new(-1920, 50)),
            (0, 50, 3840, 1080)
        );
        assert_eq!(
            combined.relative_u32(Point::new(0, 50)),
            (1920, 50, 3840, 1080)
        );

        let zero = ScreenBounds::new(0, 0, 0, 0);
        assert_eq!(zero.normalize_to_u16_range(Point::new(10, 20)), (0, 0));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn probes_evdev_and_uinput_access() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!probe_evdev_read_access(dir.path()));
        assert!(!probe_uinput_write_access(&dir.path().join("uinput")));

        let other = dir.path().join("mice");
        std::fs::write(&other, b"").unwrap();
        assert!(!probe_evdev_read_access(dir.path()));

        let ev0 = dir.path().join("event0");
        std::fs::write(&ev0, b"").unwrap();
        assert!(probe_evdev_read_access(dir.path()));
        assert!(probe_uinput_write_access(&ev0));
    }
}

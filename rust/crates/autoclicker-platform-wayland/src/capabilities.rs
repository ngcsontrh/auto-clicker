//! Wayland compositor capability detection and protocol selection.

use std::path::Path;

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

impl WaylandCapabilities {
    pub fn detect() -> Self {
        let wayland_display = std::env::var("WAYLAND_DISPLAY").ok().filter(|s| !s.is_empty());
        let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
        let desktop_env = std::env::var("XDG_CURRENT_DESKTOP")
            .ok()
            .filter(|s| !s.is_empty());
        let is_wayland_session =
            wayland_display.is_some() || session_type.eq_ignore_ascii_case("wayland");

        let has_uinput_access = Path::new("/dev/uinput").exists()
            && std::fs::OpenOptions::new()
                .write(true)
                .open("/dev/uinput")
                .is_ok();
        let has_evdev_access = Path::new("/dev/input").read_dir().is_ok();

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
    if de.contains("kde") || de.contains("plasma") || de.contains("hyprland") || de.contains("gnome")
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

/// Maps `MouseButton` to Linux `evdev` button codes (`BTN_LEFT`/`BTN_RIGHT`/`BTN_MIDDLE`).
pub const fn mouse_button_evdev_code(button: autoclicker_core::MouseButton) -> u16 {
    match button {
        autoclicker_core::MouseButton::Left => 0x110,   // BTN_LEFT
        autoclicker_core::MouseButton::Right => 0x111,  // BTN_RIGHT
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
    }
}

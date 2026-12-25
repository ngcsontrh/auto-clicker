//! Pure coordinate and hotkey helpers shared across platforms and unit tests.

use autoclicker_core::Point;

pub const DEFAULT_BUTTON_HOLD_MS: u64 = 25;
pub const DEFAULT_DOUBLE_CLICK_GAP_MS: u64 = 25;

pub fn normalize_axis(coordinate: i32, origin: i32, size: i32) -> i32 {
    if size <= 0 {
        return 0;
    }

    let normalized = (((coordinate - origin) as f64 + 0.5) * 65_536.0 / size as f64).floor() as i32;
    normalized.clamp(0, 65_535)
}

pub fn normalize_absolute_coordinates(
    screen_position: Point,
    virtual_left: i32,
    virtual_top: i32,
    virtual_width: i32,
    virtual_height: i32,
) -> (i32, i32) {
    (
        normalize_axis(screen_position.x, virtual_left, virtual_width),
        normalize_axis(screen_position.y, virtual_top, virtual_height),
    )
}

/// Converts `"F1"`..=`"F12"` to Win32 virtual-key code (`VK_F1` = 0x70).
pub fn parse_function_key_vk(key: &str) -> Option<u32> {
    let number: u32 = key.strip_prefix('F')?.parse().ok()?;
    if (1..=12).contains(&number) {
        Some(0x70 + number - 1)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_virtual_screen_origin_and_bounds() {
        assert_eq!(
            normalize_absolute_coordinates(Point::new(0, 0), 0, 0, 1920, 1080),
            (17, 30)
        );
        assert_eq!(
            normalize_absolute_coordinates(Point::new(1919, 1079), 0, 0, 1920, 1080),
            (65_518, 65_505)
        );
        assert_eq!(
            normalize_absolute_coordinates(Point::new(-1920, 0), -1920, 0, 3840, 1080),
            (8, 30)
        );
        assert_eq!(normalize_axis(50, 0, 0), 0);
    }

    #[test]
    fn parses_function_keys_to_vk() {
        assert_eq!(parse_function_key_vk("F1"), Some(0x70));
        assert_eq!(parse_function_key_vk("F6"), Some(0x75));
        assert_eq!(parse_function_key_vk("F12"), Some(0x7B));
        assert_eq!(parse_function_key_vk("F13"), None);
        assert_eq!(parse_function_key_vk("A"), None);
    }
}

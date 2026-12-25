use crate::models::AppLanguage;

#[derive(Debug, Clone, Copy)]
pub struct LocalizedStrings {
    pub app_title: &'static str,
    pub click_interval_header: &'static str,
    pub click_options_header: &'static str,
    pub click_repeat_header: &'static str,
    pub cursor_position_header: &'static str,
    pub settings_header: &'static str,
    pub hours_label: &'static str,
    pub minutes_label: &'static str,
    pub seconds_label: &'static str,
    pub milliseconds_label: &'static str,
    pub random_offset: &'static str,
    pub mouse_button_label: &'static str,
    pub mouse_button_left: &'static str,
    pub mouse_button_right: &'static str,
    pub mouse_button_middle: &'static str,
    pub click_type_label: &'static str,
    pub click_type_single: &'static str,
    pub click_type_double: &'static str,
    pub repeat_fixed: &'static str,
    pub repeat_times: &'static str,
    pub repeat_until_stopped: &'static str,
    pub current_position: &'static str,
    pub pick_location: &'static str,
    pub pick_location_tooltip: &'static str,
    pub cursor_x_label: &'static str,
    pub cursor_y_label: &'static str,
    pub hotkey_setting_label: &'static str,
    pub theme_label: &'static str,
    pub theme_system: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,
    pub language_label: &'static str,
    pub language_system: &'static str,
    pub start_button_prefix: &'static str,
    pub stop_button_prefix: &'static str,
    pub hotkey_dialog_title: &'static str,
    pub save: &'static str,
    pub cancel: &'static str,
    pub updates_label: &'static str,
    pub check_updates: &'static str,
    pub checking_updates: &'static str,
    pub update_now: &'static str,
    pub update_available_title: &'static str,
    pub update_up_to_date_title: &'static str,
    pub update_downloading_title: &'static str,
    pub update_failed_title: &'static str,
    pub error_title_auto_click: &'static str,
    pub error_title_location_pick: &'static str,
    pub error_title_settings: &'static str,
    pub error_title_hotkey: &'static str,
}

pub const EN_US: LocalizedStrings = LocalizedStrings {
    app_title: "Auto Clicker",
    click_interval_header: "Click interval",
    click_options_header: "Click options",
    click_repeat_header: "Click repeat",
    cursor_position_header: "Cursor position",
    settings_header: "Settings",
    hours_label: "Hours",
    minutes_label: "Mins",
    seconds_label: "Secs",
    milliseconds_label: "Milliseconds",
    random_offset: "Random offset",
    mouse_button_label: "Mouse button:",
    mouse_button_left: "Left",
    mouse_button_right: "Right",
    mouse_button_middle: "Middle",
    click_type_label: "Click type:",
    click_type_single: "Single",
    click_type_double: "Double",
    repeat_fixed: "Repeat",
    repeat_times: "times",
    repeat_until_stopped: "Repeat until stopped",
    current_position: "Current position",
    pick_location: "Pick location",
    pick_location_tooltip: "Move the pointer to the desired screen location and click. Press Esc to cancel.",
    cursor_x_label: "X",
    cursor_y_label: "Y",
    hotkey_setting_label: "Hotkey setting:",
    theme_label: "Theme:",
    theme_system: "System",
    theme_light: "Light",
    theme_dark: "Dark",
    language_label: "Language:",
    language_system: "System",
    start_button_prefix: "Start",
    stop_button_prefix: "Stop",
    hotkey_dialog_title: "Start/Stop hotkey",
    save: "Save",
    cancel: "Cancel",
    updates_label: "Updates:",
    check_updates: "Check for updates",
    checking_updates: "Checking...",
    update_now: "Update now",
    update_available_title: "Update available",
    update_up_to_date_title: "You're up to date",
    update_downloading_title: "Downloading update",
    update_failed_title: "Update failed",
    error_title_auto_click: "Auto-click stopped",
    error_title_location_pick: "Location picker unavailable",
    error_title_settings: "Settings unavailable",
    error_title_hotkey: "Global hotkey unavailable",
};

pub const VI_VN: LocalizedStrings = LocalizedStrings {
    app_title: "Auto Clicker",
    click_interval_header: "Khoảng thời gian nhấn",
    click_options_header: "Tùy chọn nhấn",
    click_repeat_header: "Số lần lặp",
    cursor_position_header: "Vị trí con trỏ",
    settings_header: "Cài đặt",
    hours_label: "Giờ",
    minutes_label: "Phút",
    seconds_label: "Giây",
    milliseconds_label: "Mili giây",
    random_offset: "Độ lệch ngẫu nhiên",
    mouse_button_label: "Nút chuột:",
    mouse_button_left: "Trái",
    mouse_button_right: "Phải",
    mouse_button_middle: "Giữa",
    click_type_label: "Kiểu nhấn:",
    click_type_single: "Nhấn đơn",
    click_type_double: "Nhấn đúp",
    repeat_fixed: "Lặp",
    repeat_times: "lần",
    repeat_until_stopped: "Lặp đến khi dừng",
    current_position: "Vị trí hiện tại",
    pick_location: "Chọn vị trí",
    pick_location_tooltip: "Di chuyển con trỏ đến vị trí mong muốn trên màn hình rồi nhấn chuột. Nhấn Esc để hủy.",
    cursor_x_label: "X",
    cursor_y_label: "Y",
    hotkey_setting_label: "Phím tắt:",
    theme_label: "Giao diện:",
    theme_system: "Hệ thống",
    theme_light: "Sáng",
    theme_dark: "Tối",
    language_label: "Ngôn ngữ:",
    language_system: "Hệ thống",
    start_button_prefix: "Bắt đầu",
    stop_button_prefix: "Dừng",
    hotkey_dialog_title: "Phím tắt Bắt đầu/Dừng",
    save: "Lưu",
    cancel: "Hủy",
    updates_label: "Cập nhật:",
    check_updates: "Kiểm tra cập nhật",
    checking_updates: "Đang kiểm tra...",
    update_now: "Cập nhật ngay",
    update_available_title: "Có bản cập nhật mới",
    update_up_to_date_title: "Bạn đang dùng bản mới nhất",
    update_downloading_title: "Đang tải bản cập nhật",
    update_failed_title: "Cập nhật thất bại",
    error_title_auto_click: "Đã dừng tự động nhấn",
    error_title_location_pick: "Không thể chọn vị trí",
    error_title_settings: "Không thể truy cập cài đặt",
    error_title_hotkey: "Không thể dùng phím tắt toàn cục",
};

pub const ZH_CN: LocalizedStrings = LocalizedStrings {
    app_title: "Auto Clicker",
    click_interval_header: "点击间隔",
    click_options_header: "点击选项",
    click_repeat_header: "点击重复",
    cursor_position_header: "光标位置",
    settings_header: "设置",
    hours_label: "小时",
    minutes_label: "分钟",
    seconds_label: "秒",
    milliseconds_label: "毫秒",
    random_offset: "随机偏移",
    mouse_button_label: "鼠标按键：",
    mouse_button_left: "左键",
    mouse_button_right: "右键",
    mouse_button_middle: "中键",
    click_type_label: "点击类型：",
    click_type_single: "单击",
    click_type_double: "双击",
    repeat_fixed: "重复",
    repeat_times: "次",
    repeat_until_stopped: "重复直到停止",
    current_position: "当前位置",
    pick_location: "选择位置",
    pick_location_tooltip: "将指针移动到屏幕上的目标位置并点击。按 Esc 取消。",
    cursor_x_label: "X",
    cursor_y_label: "Y",
    hotkey_setting_label: "快捷键设置：",
    theme_label: "主题：",
    theme_system: "跟随系统",
    theme_light: "浅色",
    theme_dark: "深色",
    language_label: "语言：",
    language_system: "跟随系统",
    start_button_prefix: "开始",
    stop_button_prefix: "停止",
    hotkey_dialog_title: "开始/停止快捷键",
    save: "保存",
    cancel: "取消",
    updates_label: "更新：",
    check_updates: "检查更新",
    checking_updates: "正在检查...",
    update_now: "立即更新",
    update_available_title: "发现新版本",
    update_up_to_date_title: "已是最新版本",
    update_downloading_title: "正在下载更新",
    update_failed_title: "更新失败",
    error_title_auto_click: "自动点击已停止",
    error_title_location_pick: "位置选择器不可用",
    error_title_settings: "设置不可用",
    error_title_hotkey: "全局快捷键不可用",
};

pub struct LocalizationService {
    current: AppLanguage,
    resolved: AppLanguage,
}

impl LocalizationService {
    pub fn new(language: AppLanguage) -> Self {
        let locale_hint = std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LANG"))
            .ok();
        let resolved = language.resolve_effective(locale_hint.as_deref());
        Self {
            current: language,
            resolved,
        }
    }

    pub fn current(&self) -> AppLanguage {
        self.current
    }

    pub fn resolved(&self) -> AppLanguage {
        self.resolved
    }

    pub fn set_language(&mut self, language: AppLanguage) {
        let locale_hint = std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LANG"))
            .ok();
        self.current = language;
        self.resolved = language.resolve_effective(locale_hint.as_deref());
    }

    pub fn strings(&self) -> &'static LocalizedStrings {
        match self.resolved {
            AppLanguage::Vietnamese => &VI_VN,
            AppLanguage::ChineseSimplified => &ZH_CN,
            _ => &EN_US,
        }
    }
}

impl Default for LocalizationService {
    fn default() -> Self {
        Self::new(AppLanguage::System)
    }
}

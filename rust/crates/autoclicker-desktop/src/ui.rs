use autoclicker_core::{
    AppLanguage, AppThemeMode, MouseButton, MouseClickType, FUNCTION_KEYS,
};
use gpui::*;

use crate::state::AppController;

pub struct AutoClickerView {
    controller: AppController,
}

impl AutoClickerView {
    pub fn new(controller: AppController) -> Self {
        Self { controller }
    }
}

impl Render for AutoClickerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = self.controller.palette(true);
        let strings = self.controller.strings();
        let is_running = self.controller.engine.is_running();

        let card = |title: &'static str, body: Div| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded_md()
                .bg(rgb(palette.card_bg))
                .border_1()
                .border_color(rgb(palette.card_border))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(palette.text_primary))
                        .child(title),
                )
                .child(body)
        };

        let chip = |label: String, active: bool| {
            div()
                .px_3()
                .py_1()
                .rounded_sm()
                .text_xs()
                .bg(rgb(if active {
                    palette.accent
                } else {
                    palette.subtle_bg
                }))
                .text_color(rgb(if active {
                    palette.accent_text
                } else {
                    palette.text_primary
                }))
                .child(label)
        };

        let interval_row = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .text_color(rgb(palette.text_secondary))
                    .child(format!("{}: {}", strings.hours_label, self.controller.settings.interval_hours))
                    .child(format!("{}: {}", strings.minutes_label, self.controller.settings.interval_minutes))
                    .child(format!("{}: {}", strings.seconds_label, self.controller.settings.interval_seconds))
                    .child(format!("{}: {}", strings.milliseconds_label, self.controller.settings.interval_milliseconds)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(palette.text_secondary))
                    .child(format!(
                        "{}: {} (±{} ms)",
                        strings.random_offset,
                        if self.controller.settings.is_random_offset_enabled { "ON" } else { "OFF" },
                        self.controller.settings.random_offset_milliseconds
                    )),
            );

        let options_row = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.mouse_button_label))
                    .child(
                        chip(
                            strings.mouse_button_left.to_string(),
                            self.controller.settings.mouse_button_index == MouseButton::Left.as_index(),
                        )
                        .id("btn-left")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.controller.set_mouse_button(MouseButton::Left);
                            cx.notify();
                        })),
                    )
                    .child(
                        chip(
                            strings.mouse_button_right.to_string(),
                            self.controller.settings.mouse_button_index == MouseButton::Right.as_index(),
                        )
                        .id("btn-right")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.controller.set_mouse_button(MouseButton::Right);
                            cx.notify();
                        })),
                    )
                    .child(
                        chip(
                            strings.mouse_button_middle.to_string(),
                            self.controller.settings.mouse_button_index == MouseButton::Middle.as_index(),
                        )
                        .id("btn-middle")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.controller.set_mouse_button(MouseButton::Middle);
                            cx.notify();
                        })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.click_type_label))
                    .child(
                        chip(
                            strings.click_type_single.to_string(),
                            self.controller.settings.click_type_index == MouseClickType::SingleClick.as_index(),
                        )
                        .id("click-single")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.controller.set_click_type(MouseClickType::SingleClick);
                            cx.notify();
                        })),
                    )
                    .child(
                        chip(
                            strings.click_type_double.to_string(),
                            self.controller.settings.click_type_index == MouseClickType::DoubleClick.as_index(),
                        )
                        .id("click-double")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.controller.set_click_type(MouseClickType::DoubleClick);
                            cx.notify();
                        })),
                    ),
            );

        let repeat_row = div()
            .flex()
            .flex_col()
            .gap_1()
            .text_xs()
            .text_color(rgb(palette.text_secondary))
            .child(if self.controller.settings.repeat_until_stopped {
                strings.repeat_until_stopped.to_string()
            } else {
                format!(
                    "{} {} {}",
                    strings.repeat_fixed,
                    self.controller.settings.repeat_count as u64,
                    strings.repeat_times
                )
            });

        let position_row = div()
            .flex()
            .flex_col()
            .gap_1()
            .text_xs()
            .text_color(rgb(palette.text_secondary))
            .child(if self.controller.settings.use_current_location {
                strings.current_position.to_string()
            } else {
                format!(
                    "{}: {}, {}: {}",
                    strings.cursor_x_label,
                    self.controller.settings.cursor_x as i32,
                    strings.cursor_y_label,
                    self.controller.settings.cursor_y as i32
                )
            });

        let settings_row = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.theme_label))
                    .child(
                        chip(strings.theme_system.to_string(), self.controller.theme_mode() == AppThemeMode::System)
                            .id("theme-system")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.controller.set_theme_mode(AppThemeMode::System);
                                cx.notify();
                            })),
                    )
                    .child(
                        chip(strings.theme_light.to_string(), self.controller.theme_mode() == AppThemeMode::Light)
                            .id("theme-light")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.controller.set_theme_mode(AppThemeMode::Light);
                                cx.notify();
                            })),
                    )
                    .child(
                        chip(strings.theme_dark.to_string(), self.controller.theme_mode() == AppThemeMode::Dark)
                            .id("theme-dark")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.controller.set_theme_mode(AppThemeMode::Dark);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.language_label))
                    .child(
                        chip("EN".to_string(), self.controller.localization.current() == AppLanguage::English)
                            .id("lang-en")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.controller.set_language(AppLanguage::English);
                                cx.notify();
                            })),
                    )
                    .child(
                        chip("VI".to_string(), self.controller.localization.current() == AppLanguage::Vietnamese)
                            .id("lang-vi")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.controller.set_language(AppLanguage::Vietnamese);
                                cx.notify();
                            })),
                    )
                    .child(
                        chip("ZH".to_string(), self.controller.localization.current() == AppLanguage::ChineseSimplified)
                            .id("lang-zh")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.controller.set_language(AppLanguage::ChineseSimplified);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.hotkey_setting_label))
                    .children(FUNCTION_KEYS.iter().map(|key| {
                        let key_str = (*key).to_string();
                        let active = self.controller.settings.hotkey_key == *key;
                        chip(key_str.clone(), active)
                            .id(SharedString::from(format!("hk-{key}")))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.controller.set_hotkey(&key_str);
                                cx.notify();
                            }))
                    })),
            );

        let mut root = div()
            .flex()
            .flex_col()
            .size_full()
            .p_4()
            .gap_3()
            .bg(rgb(palette.window_bg))
            .text_color(rgb(palette.text_primary))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .child(strings.app_title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(palette.text_secondary))
                            .child(format!("Backend: {}", self.controller.backend.name())),
                    ),
            );

        if let Some(err) = &self.controller.status_error {
            root = root.child(
                div()
                    .p_2()
                    .rounded_sm()
                    .bg(rgb(palette.danger_bg))
                    .text_color(rgb(palette.danger))
                    .text_xs()
                    .child(err.clone()),
            );
        }

        root.child(card(strings.click_interval_header, interval_row))
            .child(card(strings.click_options_header, options_row))
            .child(card(strings.click_repeat_header, repeat_row))
            .child(card(strings.cursor_position_header, position_row))
            .child(card(strings.settings_header, settings_row))
            .child(
                div()
                    .id("start-stop-btn")
                    .mt_1()
                    .py_2()
                    .px_4()
                    .rounded_md()
                    .flex()
                    .justify_center()
                    .bg(rgb(if is_running {
                        palette.danger
                    } else {
                        palette.accent
                    }))
                    .text_color(rgb(palette.accent_text))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.controller.start_stop_label())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.controller.toggle_start_stop();
                        cx.notify();
                    })),
            )
    }
}

pub fn run_gpui_app(controller: AppController) {
    let app = Application::new();
    app.run(move |cx| {
        let mut controller_opt = Some(controller);
        let bounds = Bounds::centered(None, size(px(460.0), px(620.0)), cx);
        let _ = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_window, cx| {
                let ctrl = controller_opt.take().expect("window opened once");
                cx.new(|_cx| AutoClickerView::new(ctrl))
            },
        );
    });
}

use std::time::Duration;

use autoclicker_core::{
    AppLanguage, AppThemeMode, MouseButton, MouseClickType, ThemePalette, FUNCTION_KEYS,
};
use gpui::*;

use crate::state::{AppController, NumericField, UpdateState};

pub struct AutoClickerView {
    controller: AppController,
    focus_handle: FocusHandle,
    close_hovered: bool,
}

impl AutoClickerView {
    pub fn new(controller: AppController, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();

        // Poll global hotkey, engine state, location picker, and update events on the UI thread.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(40))
                    .await;
                let keep_alive = this.update(cx, |view, cx| {
                    if view.controller.drain_events() {
                        if view.controller.should_quit_for_update {
                            cx.quit();
                        } else {
                            cx.notify();
                        }
                    }
                });
                if keep_alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        Self {
            controller,
            focus_handle,
            close_hovered: false,
        }
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        if self.controller.hotkey_modal_open && key == "escape" {
            self.controller.hotkey_modal_open = false;
            cx.notify();
            return;
        }
        if self.controller.is_picking_location && key == "escape" {
            self.controller.cancel_location_pick();
            cx.notify();
            return;
        }
        if self.controller.active_field.is_none() {
            return;
        }
        match key {
            "backspace" => {
                self.controller.pop_field_char();
                cx.notify();
            }
            "enter" | "escape" => {
                self.controller.commit_active_field();
                cx.notify();
            }
            s if s.len() == 1 => {
                if let Some(ch) = s.chars().next() {
                    if ch.is_ascii_digit() || ch == '-' {
                        self.controller.push_field_char(ch);
                        cx.notify();
                    }
                }
            }
            _ => {}
        }
    }

    fn numeric_box(
        &self,
        id: &'static str,
        field: NumericField,
        enabled: bool,
        width_px: f32,
        palette: ThemePalette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.controller.active_field == Some(field);
        let border = if active {
            palette.accent
        } else {
            palette.input_border
        };
        let text_color = if enabled {
            palette.text_primary
        } else {
            palette.text_secondary
        };

        let mut container = div()
            .id(id)
            .flex()
            .items_center()
            .justify_between()
            .w(px(width_px))
            .h(px(30.0))
            .px_2()
            .rounded_sm()
            .bg(rgb(palette.input_bg))
            .border_1()
            .border_color(rgb(border))
            .text_xs()
            .text_color(rgb(text_color))
            .child(self.controller.field_display(field));

        if enabled {
            container = container
                .cursor_text()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.controller.begin_edit_field(field);
                    window.focus(&this.focus_handle, cx);
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_0p5()
                        .child(
                            div()
                                .id(SharedString::from(format!("{id}-dec")))
                                .px_1()
                                .rounded_sm()
                                .text_color(rgb(palette.text_secondary))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(palette.subtle_bg)))
                                .child("−")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.controller.step_field(field, -1);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("{id}-inc")))
                                .px_1()
                                .rounded_sm()
                                .text_color(rgb(palette.text_secondary))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(palette.subtle_bg)))
                                .child("+")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.controller.step_field(field, 1);
                                    cx.notify();
                                })),
                        ),
                );
        }

        container.into_any_element()
    }

    fn radio(
        &self,
        id: &'static str,
        label: &'static str,
        selected: bool,
        palette: ThemePalette,
        on_select: impl Fn(&mut Self, &ClickEvent, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .child(
                div()
                    .w(px(16.0))
                    .h(px(16.0))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(rgb(if selected {
                        palette.accent
                    } else {
                        palette.input_border
                    }))
                    .bg(rgb(if selected {
                        palette.accent
                    } else {
                        palette.input_bg
                    }))
                    .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(rgb(
                        if selected {
                            palette.accent_text
                        } else {
                            palette.input_bg
                        },
                    ))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(palette.text_primary))
                    .child(label),
            )
            .on_click(cx.listener(on_select))
            .into_any_element()
    }
}

impl Render for AutoClickerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let system_dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let palette = self.controller.palette(system_dark);
        let strings = self.controller.strings();
        let is_running = self.controller.engine.is_running();

        let card = |title: &'static str, body: Div| {
            div()
                .flex()
                .flex_col()
                .h_full()
                .w_full()
                .gap_3()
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
                .px_2p5()
                .py_1()
                .rounded_sm()
                .text_xs()
                .cursor_pointer()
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

        // Row 1: Click interval (full width)
        let interval_body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(self.numeric_box("num-hours", NumericField::Hours, true, 78.0, palette, cx))
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.hours_label))
                    .child(self.numeric_box("num-mins", NumericField::Minutes, true, 78.0, palette, cx))
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.minutes_label))
                    .child(self.numeric_box("num-secs", NumericField::Seconds, true, 78.0, palette, cx))
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.seconds_label))
                    .child(self.numeric_box("num-ms", NumericField::Milliseconds, true, 90.0, palette, cx))
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.milliseconds_label)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("chk-random-offset")
                            .flex()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .child(
                                div()
                                    .w(px(16.0))
                                    .h(px(16.0))
                                    .rounded_sm()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .border_1()
                                    .border_color(rgb(if self.controller.settings.is_random_offset_enabled {
                                        palette.accent
                                    } else {
                                        palette.input_border
                                    }))
                                    .bg(rgb(if self.controller.settings.is_random_offset_enabled {
                                        palette.accent
                                    } else {
                                        palette.input_bg
                                    }))
                                    .text_xs()
                                    .text_color(rgb(palette.accent_text))
                                    .child(if self.controller.settings.is_random_offset_enabled {
                                        "✓"
                                    } else {
                                        ""
                                    }),
                            )
                            .child(div().text_xs().text_color(rgb(palette.text_primary)).child(strings.random_offset))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let next = !this.controller.settings.is_random_offset_enabled;
                                this.controller.set_random_offset_enabled(next);
                                cx.notify();
                            })),
                    )
                    .child(self.numeric_box(
                        "num-offset",
                        NumericField::RandomOffsetMs,
                        self.controller.settings.is_random_offset_enabled,
                        86.0,
                        palette,
                        cx,
                    ))
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.milliseconds_label)),
            );

        // Row 2 Left: Click options
        let options_body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(88.0))
                            .text_xs()
                            .text_color(rgb(palette.text_secondary))
                            .child(strings.mouse_button_label),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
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
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(88.0))
                            .text_xs()
                            .text_color(rgb(palette.text_secondary))
                            .child(strings.click_type_label),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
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
                    ),
            );

        // Row 2 Right: Click repeat
        let repeat_fixed = !self.controller.settings.repeat_until_stopped;
        let repeat_body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.radio(
                        "radio-repeat-fixed",
                        strings.repeat_fixed,
                        repeat_fixed,
                        palette,
                        |this, _, _, cx| {
                            this.controller.set_repeat_until_stopped(false);
                            cx.notify();
                        },
                        cx,
                    ))
                    .child(self.numeric_box(
                        "num-repeat-count",
                        NumericField::RepeatCount,
                        repeat_fixed,
                        92.0,
                        palette,
                        cx,
                    ))
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.repeat_times)),
            )
            .child(self.radio(
                "radio-repeat-until-stopped",
                strings.repeat_until_stopped,
                self.controller.settings.repeat_until_stopped,
                palette,
                |this, _, _, cx| {
                    this.controller.set_repeat_until_stopped(true);
                    cx.notify();
                },
                cx,
            ));

        // Row 3 Left: Cursor position
        let fixed_pos = !self.controller.settings.use_current_location;
        let position_body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.radio(
                "radio-pos-current",
                strings.current_position,
                self.controller.settings.use_current_location,
                palette,
                |this, _, _, cx| {
                    this.controller.set_use_current_location(true);
                    cx.notify();
                },
                cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.radio(
                        "radio-pos-fixed",
                        strings.pick_location,
                        fixed_pos,
                        palette,
                        |this, _, _, cx| {
                            this.controller.set_use_current_location(false);
                            cx.notify();
                        },
                        cx,
                    ))
                    .child(
                        div()
                            .id("btn-pick-location")
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .border_1()
                            .border_color(rgb(if self.controller.is_picking_location {
                                palette.accent
                            } else {
                                palette.input_border
                            }))
                            .bg(rgb(palette.subtle_bg))
                            .text_xs()
                            .text_color(rgb(palette.text_primary))
                            .cursor_pointer()
                            .child(if self.controller.is_picking_location {
                                "Esc"
                            } else {
                                "◎"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.controller.is_picking_location {
                                    this.controller.cancel_location_pick();
                                } else {
                                    this.controller.start_location_pick();
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .pl_6()
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.cursor_x_label))
                    .child(self.numeric_box("num-x", NumericField::CursorX, fixed_pos, 82.0, palette, cx))
                    .child(div().text_xs().text_color(rgb(palette.text_secondary)).child(strings.cursor_y_label))
                    .child(self.numeric_box("num-y", NumericField::CursorY, fixed_pos, 82.0, palette, cx)),
            );

        // Row 3 Right: Settings
        let settings_body = div()
            .flex()
            .flex_col()
            .gap_2p5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(88.0))
                            .text_xs()
                            .text_color(rgb(palette.text_secondary))
                            .child(strings.hotkey_setting_label),
                    )
                    .child(
                        div()
                            .id("btn-open-hotkey")
                            .px_3()
                            .py_1()
                            .min_w(px(64.0))
                            .rounded_sm()
                            .border_1()
                            .border_color(rgb(palette.input_border))
                            .bg(rgb(palette.input_bg))
                            .text_xs()
                            .text_color(rgb(palette.text_primary))
                            .cursor_pointer()
                            .child(self.controller.settings.hotkey_key.clone())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.controller.hotkey_modal_open = !this.controller.hotkey_modal_open;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(88.0))
                            .text_xs()
                            .text_color(rgb(palette.text_secondary))
                            .child(strings.theme_label),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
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
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(88.0))
                            .text_xs()
                            .text_color(rgb(palette.text_secondary))
                            .child(strings.language_label),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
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
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(88.0))
                            .text_xs()
                            .text_color(rgb(palette.text_secondary))
                            .child(strings.updates_label),
                    )
                    .child(
                        div()
                            .id("btn-check-updates")
                            .px_2p5()
                            .py_1()
                            .rounded_sm()
                            .border_1()
                            .border_color(rgb(palette.input_border))
                            .bg(rgb(palette.subtle_bg))
                            .text_xs()
                            .text_color(rgb(palette.text_primary))
                            .cursor_pointer()
                            .hover(|s| s.border_color(rgb(palette.accent)))
                            .child(match self.controller.update_state {
                                UpdateState::Checking => strings.checking_updates,
                                _ => strings.check_updates,
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.controller.check_for_updates();
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(palette.text_secondary))
                            .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                    ),
            );

        let mut content = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w_full()
            .max_w(px(648.0))
            .gap_3();

        if let Some(info) = &self.controller.status_info {
            content = content.child(
                div()
                    .flex_shrink_0()
                    .p_2()
                    .rounded_sm()
                    .bg(rgb(palette.subtle_bg))
                    .text_color(rgb(palette.text_primary))
                    .text_xs()
                    .child(info.clone()),
            );
        }

        if let Some(err) = &self.controller.status_error {
            content = content.child(
                div()
                    .flex_shrink_0()
                    .p_2()
                    .rounded_sm()
                    .bg(rgb(palette.danger_bg))
                    .text_color(rgb(palette.danger))
                    .text_xs()
                    .child(err.clone()),
            );
        }

        match &self.controller.update_state {
            UpdateState::Idle | UpdateState::Checking => {}
            UpdateState::UpToDate(ver) => {
                content = content.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_2()
                        .rounded_sm()
                        .bg(rgb(palette.subtle_bg))
                        .text_xs()
                        .text_color(rgb(palette.text_primary))
                        .child(format!("{}: {ver}", strings.update_up_to_date_title))
                        .child(
                            div()
                                .id("btn-dismiss-update")
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .text_color(rgb(palette.text_secondary))
                                .child("✕")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.controller.dismiss_update_status();
                                    cx.notify();
                                })),
                        ),
                );
            }
            UpdateState::Available(release) => {
                let tag = release.tag_name.clone();
                content = content.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .rounded_sm()
                        .bg(rgb(palette.card_bg))
                        .border_1()
                        .border_color(rgb(palette.accent))
                        .text_xs()
                        .child(
                            div()
                                .text_color(rgb(palette.text_primary))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!("{}: {tag}", strings.update_available_title)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id("btn-update-now")
                                        .px_2p5()
                                        .py_1()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .bg(rgb(palette.accent))
                                        .text_color(rgb(palette.accent_text))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(strings.update_now)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.controller.start_update_download();
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("btn-cancel-update")
                                        .px_2()
                                        .py_1()
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .bg(rgb(palette.subtle_bg))
                                        .text_color(rgb(palette.text_primary))
                                        .child(strings.cancel)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.controller.dismiss_update_status();
                                            cx.notify();
                                        })),
                                ),
                        ),
                );
            }
            UpdateState::Downloading(tag) => {
                content = content.child(
                    div()
                        .flex_shrink_0()
                        .px_3()
                        .py_2()
                        .rounded_sm()
                        .bg(rgb(palette.subtle_bg))
                        .text_xs()
                        .text_color(rgb(palette.text_primary))
                        .child(format!("{}: {tag}...", strings.update_downloading_title)),
                );
            }
            UpdateState::Error(msg) => {
                content = content.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .rounded_sm()
                        .bg(rgb(palette.danger_bg))
                        .text_xs()
                        .text_color(rgb(palette.danger))
                        .child(format!("{}: {msg}", strings.update_failed_title))
                        .child(
                            div()
                                .id("btn-dismiss-update-err")
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .cursor_pointer()
                                .child("✕")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.controller.dismiss_update_status();
                                    cx.notify();
                                })),
                        ),
                );
            }
        }

        content = content
            .child(div().flex_shrink_0().child(card(strings.click_interval_header, interval_body)))
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .w_full()
                    .items_stretch()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(card(strings.click_options_header, options_body)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(card(strings.click_repeat_header, repeat_body)),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .w_full()
                    .items_stretch()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(card(strings.cursor_position_header, position_body)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(card(strings.settings_header, settings_body)),
                    ),
            )
            .child(
                div()
                    .id("start-stop-btn")
                    .flex_shrink_0()
                    .w_full()
                    .h(px(42.0))
                    .rounded_md()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .bg(rgb(if is_running {
                        palette.danger
                    } else {
                        palette.accent
                    }))
                    .text_color(rgb(palette.accent_text))
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.controller.start_stop_label())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.controller.toggle_start_stop();
                        cx.notify();
                    })),
            );

        if self.controller.hotkey_modal_open {
            let picker = div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded_md()
                .bg(rgb(palette.card_bg))
                .border_1()
                .border_color(rgb(palette.accent))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(strings.hotkey_dialog_title),
                        )
                        .child(
                            div()
                                .id("btn-close-hotkey")
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .text_xs()
                                .cursor_pointer()
                                .bg(rgb(palette.subtle_bg))
                                .child(strings.cancel)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.controller.hotkey_modal_open = false;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1p5()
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
            content = content.child(picker);
        }

        let close_color = rgb(if self.close_hovered {
            0xffffff
        } else {
            palette.text_primary
        });

        let close_icon = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let mut builder = PathBuilder::stroke(px(1.1));
                builder.move_to(point(bounds.left(), bounds.top()));
                builder.line_to(point(bounds.right(), bounds.bottom()));
                builder.move_to(point(bounds.right(), bounds.top()));
                builder.line_to(point(bounds.left(), bounds.bottom()));
                if let Ok(path) = builder.build() {
                    window.paint_path(path, close_color);
                }
            },
        )
        .w(px(10.0))
        .h(px(10.0));

        // Custom theme-aware titlebar (independent of OS system theme).
        let titlebar = div()
            .id("custom-titlebar")
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(36.0))
            .bg(rgb(palette.window_bg))
            .border_b_1()
            .border_color(rgb(palette.card_border))
            .child(
                div()
                    .id("titlebar-drag-area")
                    .window_control_area(WindowControlArea::Drag)
                    .flex()
                    .items_center()
                    .flex_1()
                    .h_full()
                    .pl_3()
                    .gap_2()
                    .child(
                        div()
                            .w(px(10.0))
                            .h(px(10.0))
                            .rounded_full()
                            .bg(rgb(palette.accent)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .line_height(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.text_primary))
                            .child(strings.app_title),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .child(
                        div()
                            .id("win-btn-min")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(46.0))
                            .h_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(palette.subtle_bg)))
                            .child(div().w(px(10.0)).h(px(1.0)).bg(rgb(palette.text_primary)))
                            .on_click(|_, window, _| {
                                window.minimize_window();
                            }),
                    )
                    .child(
                        div()
                            .id("win-btn-max")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(46.0))
                            .h_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(palette.subtle_bg)))
                            .child(
                                div()
                                    .w(px(10.0))
                                    .h(px(10.0))
                                    .border_1()
                                    .border_color(rgb(palette.text_primary))
                                    .rounded(px(1.0)),
                            )
                            .on_click(|_, window, _| {
                                window.zoom_window();
                            }),
                    )
                    .child(
                        div()
                            .id("win-btn-close")
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(46.0))
                            .h_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(0xc42b1c)))
                            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                                if this.close_hovered != *hovered {
                                    this.close_hovered = *hovered;
                                    cx.notify();
                                }
                            }))
                            .child(close_icon)
                            .on_click(|_, window, _| {
                                window.remove_window();
                            }),
                    ),
            );

        div()
            .id("root-container")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(palette.window_bg))
            .text_color(rgb(palette.text_primary))
            .child(titlebar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .w_full()
                    .items_center()
                    .justify_start()
                    .p_4()
                    .child(content),
            )
    }
}

pub fn run_gpui_app(controller: AppController) {
    let app = gpui_platform::application();
    app.run(move |cx| {
        cx.on_window_closed(|cx, _window_id| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let mut controller_opt = Some(controller);
        let bounds = Bounds::centered(None, size(px(680.0), px(660.0)), cx);
        cx.open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Auto Clicker".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_decorations: Some(WindowDecorations::Client),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(660.0), px(620.0))),
                ..Default::default()
            },
            move |_window, cx| {
                let ctrl = controller_opt.take().expect("window opened once");
                cx.new(|cx| AutoClickerView::new(ctrl, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

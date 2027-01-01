use gpui::{
    App, Context, FontWeight, Render, Window, div, hsla, prelude::*, px, rgb,
};

use crate::state::{
    AppRuntimeState, SidebarTab, WIDGET_CORNER_RADIUS, WidgetConfig, WidgetKind,
    clamp_to_canvas, snap_to_canvas_grid,
};
use crate::win32;

pub struct ManagerView {
    hwnd_configured: bool,
}

impl ManagerView {
    pub fn new() -> Self {
        Self {
            hwnd_configured: false,
        }
    }

    fn ensure_hwnd_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hwnd_configured {
            return;
        }
        if let Some(hwnd) = win32::hwnd_from_window(window) {
            cx.global_mut::<AppRuntimeState>().manager_hwnd = Some(hwnd.0 as isize);
            window.on_window_should_close(cx, |window, _cx| {
                if let Some(hwnd) = win32::hwnd_from_window(window) {
                    win32::hide_window(hwnd);
                }
                false
            });
            self.hwnd_configured = true;
        }
    }

    fn refresh_canvas(cx: &mut App) {
        let handle = cx.global::<AppRuntimeState>().canvas_handle;
        if let Some(h) = handle {
            let _ = h.update(cx, |_, window, _| {
                window.refresh();
            });
        }
    }

    fn snap_widget(widget_id: &str, anchor: Anchor, cx: &mut App) {
        let state = cx.global_mut::<AppRuntimeState>();
        let (cw, ch) = state.canvas_size;
        if let Some(cfg) = state.get_widget_mut(widget_id) {
            let (ww, wh) = cfg.logical_size();
            let (tx, ty) = match anchor {
                Anchor::TopLeft => (20.0, 20.0),
                Anchor::TopRight => (cw - ww - 20.0, 20.0),
                Anchor::Center => ((cw - ww) / 2.0, (ch - wh) / 2.0),
                Anchor::BottomRight => (cw - ww - 20.0, ch - wh - 20.0),
            };
            let (sx, sy) = snap_to_canvas_grid(tx, ty, ww, wh, cw, ch);
            cfg.x = sx.round() as i32;
            cfg.y = sy.round() as i32;
        }
        state.save();
        Self::refresh_canvas(cx);
    }

    fn render_sidebar(
        &self,
        active_tab: SidebarTab,
        in_use_count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .w(px(196.0))
            .h_full()
            .flex()
            .flex_col()
            .p(px(14.0))
            .gap(px(6.0))
            .bg(rgb(0x0d1117))
            .border_r_1()
            .border_color(hsla(0.0, 0.0, 1.0, 0.07))
            .child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .mb(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .size(px(26.0))
                            .rounded(px(8.0))
                            .bg(rgb(0x2563eb))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xffffff))
                            .child("A"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xf3f4f6))
                                    .child("Alaat"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgb(0x6b7280))
                                    .child("Desktop Widgets"),
                            ),
                    ),
            )
            .child(
                div()
                    .px(px(10.0))
                    .pb(px(4.0))
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(0x6b7280))
                    .child("LIBRARY"),
            )
            .child(sidebar_item(
                "tab-widgets",
                "Widgets",
                None,
                active_tab == SidebarTab::Widgets,
                cx.listener(|_, _, _, cx| {
                    cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::Widgets;
                    cx.notify();
                }),
            ))
            .child(sidebar_item(
                "tab-in-use",
                "In Use",
                Some(in_use_count),
                active_tab == SidebarTab::InUse,
                cx.listener(|_, _, _, cx| {
                    cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::InUse;
                    cx.notify();
                }),
            ))
            .child(div().flex_1())
            .child(
                div()
                    .p(px(10.0))
                    .rounded(px(10.0))
                    .bg(hsla(0.0, 0.0, 1.0, 0.04))
                    .border_1()
                    .border_color(hsla(0.0, 0.0, 1.0, 0.06))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(0xd1d5db))
                            .child("Running in Tray"),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(rgb(0x6b7280))
                            .child("Single desktop layer — Rainmeter style."),
                    ),
            )
    }

    fn render_widgets_tab(
        &self,
        all_widgets: Vec<WidgetConfig>,
        widgets_visible: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut grid = div().flex().flex_col().gap(px(10.0));

        for chunk in all_widgets.chunks(2) {
            let mut row = div().flex().items_stretch().gap(px(10.0));
            for cfg in chunk {
                let wid = cfg.id.clone();
                let enabled = cfg.enabled;
                let (dw, dh) = cfg.kind.default_size();
                let size_badge = match cfg.kind {
                    WidgetKind::DigitalClock => "128px",
                    _ => {
                        if dw == 160.0 && dh == 160.0 {
                            "160×160"
                        } else if dw == 340.0 && dh == 160.0 {
                            "340×160"
                        } else {
                            "340×340"
                        }
                    }
                };

                let preview = match cfg.kind {
                    WidgetKind::DigitalClock => div()
                        .w(px(110.0))
                        .h(px(64.0))
                        .rounded(px(WIDGET_CORNER_RADIUS))
                        .bg(rgb(0x111827))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .text_size(px(24.0))
                                .font_weight(FontWeight::LIGHT)
                                .text_color(rgb(0xffffff))
                                .child(cfg.format_time()),
                        )
                        .into_any_element(),
                    WidgetKind::Date => div()
                        .size(px(64.0))
                        .rounded(px(WIDGET_CORNER_RADIUS))
                        .bg(rgb(0x111214))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xff453a))
                                        .child(cfg.format_weekday_short()),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.5))
                                        .text_color(rgb(0x9ca3af))
                                        .child(cfg.format_month_short()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(30.0))
                                .line_height(px(30.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xffffff))
                                .child(cfg.format_day_num()),
                        )
                        .into_any_element(),
                    WidgetKind::DayProgress => div()
                        .size(px(64.0))
                        .p(px(6.0))
                        .rounded(px(WIDGET_CORNER_RADIUS))
                        .bg(rgb(0xffffff))
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(8.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0x0a0a0a))
                                .child("Day"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .child(crate::desktop_canvas::render_dot_matrix(6, 4, 0.67)),
                        )
                        .into_any_element(),
                    WidgetKind::YearProgress => div()
                        .size(px(64.0))
                        .p(px(5.0))
                        .rounded(px(WIDGET_CORNER_RADIUS))
                        .bg(rgb(0xffffff))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(8.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0x0a0a0a))
                                .child("Year"),
                        )
                        .child(
                            div()
                                .flex_1()
                                .child(crate::desktop_canvas::render_dot_matrix(10, 7, 0.31)),
                        )
                        .into_any_element(),
                    WidgetKind::MonthCalendar => div()
                        .size(px(64.0))
                        .p(px(6.0))
                        .rounded(px(WIDGET_CORNER_RADIUS))
                        .bg(rgb(0xffffff))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(8.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0x0a0a0a))
                                .child(cfg.format_month_short()),
                        )
                        .child(
                            div()
                                .size(px(18.0))
                                .rounded_full()
                                .bg(rgb(0x0a0a0a))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(9.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xffffff))
                                .child(cfg.format_day_num()),
                        )
                        .into_any_element(),
                    WidgetKind::WeekStrip => div()
                        .w(px(110.0))
                        .h(px(56.0))
                        .p(px(7.0))
                        .rounded(px(WIDGET_CORNER_RADIUS))
                        .bg(rgb(0xffffff))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(8.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0x0a0a0a))
                                .child(cfg.format_month_short()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_size(px(8.0)).text_color(rgb(0x6b7280)).child("Mo"))
                                .child(div().text_size(px(8.0)).text_color(rgb(0x6b7280)).child("Tu"))
                                .child(
                                    div()
                                        .size(px(16.0))
                                        .rounded_full()
                                        .bg(rgb(0x0a0a0a))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(8.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xffffff))
                                        .child(cfg.format_day_num()),
                                )
                                .child(div().text_size(px(8.0)).text_color(rgb(0x6b7280)).child("Th"))
                                .child(div().text_size(px(8.0)).text_color(rgb(0x6b7280)).child("Fr")),
                        )
                        .into_any_element(),
                    WidgetKind::CalendarSplit => div()
                        .w(px(110.0))
                        .h(px(56.0))
                        .p(px(7.0))
                        .rounded(px(WIDGET_CORNER_RADIUS))
                        .bg(rgb(0xffffff))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(7.5))
                                        .text_color(rgb(0x9ca3af))
                                        .child(cfg.format_month_short()),
                                )
                                .child(
                                    div()
                                        .text_size(px(22.0))
                                        .line_height(px(22.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0x0a0a0a))
                                        .child(cfg.format_day_num()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(7.5))
                                .text_color(rgb(0x6b7280))
                                .child("M T W\n1 2 3\n4 5 6"),
                        )
                        .into_any_element(),
                };

                row = row.child(
                    div()
                        .flex_1()
                        .p(px(10.0))
                        .rounded(px(WIDGET_CORNER_RADIUS))
                        .bg(rgb(0x0f172a))
                        .border_1()
                        .border_color(hsla(0.0, 0.0, 1.0, 0.09))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(preview)
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xf9fafb))
                                        .child(cfg.kind.display_name()),
                                )
                                .child(badge(size_badge))
                                .child(action_button(
                                    format!("toggle-{}", cfg.id),
                                    if enabled { "Remove" } else { "Add" },
                                    !enabled,
                                    cx.listener(move |_, _, _, cx| {
                                        {
                                            let state = cx.global_mut::<AppRuntimeState>();
                                            let (cw, ch) = state.canvas_size;
                                            if let Some(w) = state.get_widget_mut(&wid) {
                                                w.enabled = !w.enabled;
                                                if w.enabled {
                                                    let (ww, wh) = w.logical_size();
                                                    let (cx_pos, cy_pos) = clamp_to_canvas(
                                                        w.x as f32, w.y as f32, ww, wh, cw, ch,
                                                    );
                                                    w.x = cx_pos.round() as i32;
                                                    w.y = cy_pos.round() as i32;
                                                    state.persisted.widgets_visible = true;
                                                }
                                            }
                                            state.save();
                                        }
                                        Self::refresh_canvas(cx);
                                        cx.notify();
                                    }),
                                )),
                        ),
                );
            }
            if chunk.len() == 1 {
                row = row.child(div().flex_1());
            }
            grid = grid.child(row);
        }

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(18.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xf9fafb))
                                    .child("Widgets"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(0x9ca3af))
                                    .child("Rainmeter-style widgets on a single desktop layer (8px radius)."),
                            ),
                    )
                    .child(action_button(
                        "toggle-all-visibility",
                        if widgets_visible {
                            "Hide All"
                        } else {
                            "Show All"
                        },
                        false,
                        cx.listener(|_, _, _, cx| {
                            {
                                let state = cx.global_mut::<AppRuntimeState>();
                                state.persisted.widgets_visible = !state.persisted.widgets_visible;
                                state.save();
                            }
                            Self::refresh_canvas(cx);
                            cx.notify();
                        }),
                    )),
            )
            .child(grid)
    }

    fn render_in_use_tab(
        &self,
        active_widgets: Vec<WidgetConfig>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if active_widgets.is_empty() {
            return div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .py(px(64.0))
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(0xe5e7eb))
                        .child("No widgets in use"),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(rgb(0x9ca3af))
                        .child("Add widgets from the Widgets tab to place them on your desktop."),
                )
                .child(action_button(
                    "go-to-widgets",
                    "Browse Widgets",
                    true,
                    cx.listener(|_, _, _, cx| {
                        cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::Widgets;
                        cx.notify();
                    }),
                ))
                .into_any_element();
        }

        let mut list = div().flex().flex_col().gap(px(12.0)).child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xf9fafb))
                        .child("In Use"),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(rgb(0x9ca3af))
                        .child("Manage active widgets on your desktop layer."),
                ),
        );

        for cfg in active_widgets {
            let id_remove = cfg.id.clone();
            let id_24h = cfg.id.clone();
            let id_sec = cfg.id.clone();
            let id_date = cfg.id.clone();
            let id_tl = cfg.id.clone();
            let id_tr = cfg.id.clone();
            let id_c = cfg.id.clone();
            let id_br = cfg.id.clone();
            let (ew, eh) = cfg.logical_size();

            list = list.child(
                div()
                    .p(px(14.0))
                    .rounded(px(WIDGET_CORNER_RADIUS))
                    .bg(rgb(0x0f172a))
                    .border_1()
                    .border_color(hsla(0.0, 0.0, 1.0, 0.09))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(14.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xf9fafb))
                                            .child(cfg.kind.display_name()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(rgb(0x94a3b8))
                                            .child(format!(
                                                "Position: ({}, {})  •  Size: {}×{}px  •  Radius: {}px",
                                                cfg.x,
                                                cfg.y,
                                                ew as i32,
                                                eh as i32,
                                                WIDGET_CORNER_RADIUS as i32
                                            )),
                                    ),
                            )
                            .child(action_button(
                                format!("remove-{}", cfg.id),
                                "Remove",
                                false,
                                cx.listener(move |_, _, _, cx| {
                                    {
                                        let state = cx.global_mut::<AppRuntimeState>();
                                        if let Some(w) = state.get_widget_mut(&id_remove) {
                                            w.enabled = false;
                                        }
                                        state.save();
                                    }
                                    Self::refresh_canvas(cx);
                                    cx.notify();
                                }),
                            )),
                    )
                    .when(cfg.kind == WidgetKind::DigitalClock, |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(chip_button(
                                    format!("24h-{}", cfg.id),
                                    "24-Hour",
                                    cfg.use_24h,
                                    cx.listener(move |_, _, _, cx| {
                                        {
                                            let state = cx.global_mut::<AppRuntimeState>();
                                            if let Some(w) = state.get_widget_mut(&id_24h) {
                                                w.use_24h = !w.use_24h;
                                            }
                                            state.save();
                                        }
                                        Self::refresh_canvas(cx);
                                        cx.notify();
                                    }),
                                ))
                                .child(chip_button(
                                    format!("sec-{}", cfg.id),
                                    "Seconds",
                                    cfg.show_seconds,
                                    cx.listener(move |_, _, _, cx| {
                                        {
                                            let state = cx.global_mut::<AppRuntimeState>();
                                            if let Some(w) = state.get_widget_mut(&id_sec) {
                                                w.show_seconds = !w.show_seconds;
                                            }
                                            state.save();
                                        }
                                        Self::refresh_canvas(cx);
                                        cx.notify();
                                    }),
                                ))
                                .child(chip_button(
                                    format!("date-{}", cfg.id),
                                    "Show Date",
                                    cfg.show_date,
                                    cx.listener(move |_, _, _, cx| {
                                        {
                                            let state = cx.global_mut::<AppRuntimeState>();
                                            if let Some(w) = state.get_widget_mut(&id_date) {
                                                w.show_date = !w.show_date;
                                            }
                                            state.save();
                                        }
                                        Self::refresh_canvas(cx);
                                        cx.notify();
                                    }),
                                )),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(chip_button(
                                format!("tl-{}", cfg.id),
                                "Top-Left",
                                false,
                                cx.listener(move |_, _, _, cx| {
                                    Self::snap_widget(&id_tl, Anchor::TopLeft, cx);
                                    cx.notify();
                                }),
                            ))
                            .child(chip_button(
                                format!("tr-{}", cfg.id),
                                "Top-Right",
                                false,
                                cx.listener(move |_, _, _, cx| {
                                    Self::snap_widget(&id_tr, Anchor::TopRight, cx);
                                    cx.notify();
                                }),
                            ))
                            .child(chip_button(
                                format!("c-{}", cfg.id),
                                "Center",
                                false,
                                cx.listener(move |_, _, _, cx| {
                                    Self::snap_widget(&id_c, Anchor::Center, cx);
                                    cx.notify();
                                }),
                            ))
                            .child(chip_button(
                                format!("br-{}", cfg.id),
                                "Bottom-Right",
                                false,
                                cx.listener(move |_, _, _, cx| {
                                    Self::snap_widget(&id_br, Anchor::BottomRight, cx);
                                    cx.notify();
                                }),
                            )),
                    ),
            );
        }

        list.into_any_element()
    }
}

enum Anchor {
    TopLeft,
    TopRight,
    Center,
    BottomRight,
}

fn badge(text: &'static str) -> impl IntoElement {
    div()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(999.0))
        .bg(hsla(0.0, 0.0, 1.0, 0.06))
        .border_1()
        .border_color(hsla(0.0, 0.0, 1.0, 0.08))
        .text_size(px(10.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(0x94a3b8))
        .child(text)
}

fn sidebar_item(
    id: &'static str,
    label: &'static str,
    count: Option<usize>,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .flex()
        .items_center()
        .justify_between()
        .bg(if active {
            hsla(0.58, 0.8, 0.55, 0.18)
        } else {
            hsla(0.0, 0.0, 0.0, 0.0)
        })
        .border_1()
        .border_color(if active {
            hsla(0.58, 0.8, 0.65, 0.35)
        } else {
            hsla(0.0, 0.0, 0.0, 0.0)
        })
        .cursor_pointer()
        .hover(|s| s.bg(hsla(0.0, 0.0, 1.0, 0.07)))
        .on_click(on_click)
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active { rgb(0xffffff) } else { rgb(0xcbd5e1) })
                .child(label),
        )
        .when_some(count, |el, c| {
            el.child(
                div()
                    .px(px(6.0))
                    .py(px(1.0))
                    .rounded(px(999.0))
                    .bg(hsla(0.0, 0.0, 1.0, 0.09))
                    .text_size(px(10.5))
                    .text_color(rgb(0xe2e8f0))
                    .child(c.to_string()),
            )
        })
}

fn action_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    primary: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px(px(14.0))
        .py(px(7.0))
        .rounded(px(8.0))
        .bg(if primary {
            rgb(0x2563eb)
        } else {
            rgb(0x1f2937)
        })
        .border_1()
        .border_color(if primary {
            hsla(0.58, 0.9, 0.72, 0.35)
        } else {
            hsla(0.0, 0.0, 1.0, 0.1)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if primary {
                rgb(0x3b82f6)
            } else {
                rgb(0x374151)
            })
        })
        .on_click(on_click)
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(0xffffff))
        .child(label.into())
}

fn chip_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(7.0))
        .bg(if active {
            hsla(0.58, 0.85, 0.55, 0.25)
        } else {
            hsla(0.0, 0.0, 1.0, 0.05)
        })
        .border_1()
        .border_color(if active {
            hsla(0.58, 0.85, 0.65, 0.55)
        } else {
            hsla(0.0, 0.0, 1.0, 0.09)
        })
        .cursor_pointer()
        .hover(|s| s.bg(hsla(0.0, 0.0, 1.0, 0.1)))
        .on_click(on_click)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active { rgb(0xe0f2fe) } else { rgb(0xcbd5e1) })
        .child(label.into())
}

impl Render for ManagerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_hwnd_setup(window, cx);

        let (active_tab, widgets_visible, all_widgets, active_widgets) = {
            let state = cx.global::<AppRuntimeState>();
            let all = state.persisted.widgets.clone();
            let active: Vec<WidgetConfig> = state
                .persisted
                .widgets
                .iter()
                .filter(|w| w.enabled)
                .cloned()
                .collect();
            (
                state.active_tab,
                state.persisted.widgets_visible,
                all,
                active,
            )
        };

        let in_use_count = active_widgets.len();

        let body = match active_tab {
            SidebarTab::Widgets => self
                .render_widgets_tab(all_widgets, widgets_visible, cx)
                .into_any_element(),
            SidebarTab::InUse => self
                .render_in_use_tab(active_widgets, cx)
                .into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .bg(rgb(0x090d12))
            .text_color(rgb(0xf3f4f6))
            .child(self.render_sidebar(active_tab, in_use_count, cx))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .p(px(16.0))
                    .child(
                        div()
                            .size_full()
                            .rounded(px(16.0))
                            .bg(rgb(0x11161d))
                            .border_1()
                            .border_color(hsla(0.0, 0.0, 1.0, 0.08))
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .child(
                                div()
                                    .h(px(38.0))
                                    .px(px(14.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .bg(hsla(0.0, 0.0, 1.0, 0.025))
                                    .border_b_1()
                                    .border_color(hsla(0.0, 0.0, 1.0, 0.06))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(div().size(px(10.0)).rounded_full().bg(rgb(0xff5f57)))
                                            .child(div().size(px(10.0)).rounded_full().bg(rgb(0xfebc2e)))
                                            .child(div().size(px(10.0)).rounded_full().bg(rgb(0x28c840))),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(0x94a3b8))
                                            .child(match active_tab {
                                                SidebarTab::Widgets => "Widget Gallery",
                                                SidebarTab::InUse => "Active Desktop Widgets",
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(rgb(0x64748b))
                                            .child(if widgets_visible { "Visible" } else { "Hidden" }),
                                    ),
                            )
                            .child(div().flex_1().p(px(20.0)).overflow_hidden().child(body)),
                    ),
            )
    }
}

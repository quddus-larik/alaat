use gpui::{
    App, Context, FontWeight, Render, Window, WindowAppearance, div, hsla, prelude::*, px, rgb, svg,
};

use crate::state::{
    AppRuntimeState, SidebarTab, ThemeMode, WidgetConfig, WidgetKind, clamp_to_canvas,
    snap_to_canvas_grid,
};
use crate::win32;

/// HeroUI Light & Dark Mode tokens mapped from OKLCH -> sRGB.
#[derive(Clone, Copy)]
struct ThemePalette {
    is_dark: bool,
    bg_shell: u32,
    bg_sidebar: u32,
    bg_window: u32,
    bg_card: u32,
    bg_preview_well: u32,
    bg_surface: u32,
    bg_surface_hover: u32,
    border: u32,
    separator: u32,
    accent: u32,
    accent_hover: u32,
    accent_fg: u32,
    text_primary: u32,
    text_secondary: u32,
    text_tertiary: u32,
    text_eyebrow: u32,
}

impl ThemePalette {
    fn from_appearance(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Light | WindowAppearance::VibrantLight => Self::light(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
        }
    }

    fn light() -> Self {
        Self {
            is_dark: false,
            bg_shell: 0xf5f5f5,         // --background: oklch(97.02% 0.0014 0)
            bg_sidebar: 0xefefef,       // subtle light rail
            bg_window: 0xf5f5f5,        // --background
            bg_card: 0xffffff,          // --surface: oklch(100% 0.0007 0)
            bg_preview_well: 0xf0f0f2,  // --surface-secondary: oklch(95.24% 0.0011 0)
            bg_surface: 0xececee,       // --default: oklch(94% 0.0014 0)
            bg_surface_hover: 0xe2e2e5, // --surface-tertiary: oklch(93.73% 0.0011 0)
            border: 0xe0e0e2,           // --border: oklch(90% 0.0014 0)
            separator: 0xe5e5e7,        // --separator: oklch(92% 0.0014 0)
            accent: 0x0a0a0a,           // --accent: oklch(0 0 0)
            accent_hover: 0x262626,
            accent_fg: 0xfcfcfc,        // --accent-foreground: oklch(99.11% 0 0)
            text_primary: 0x18181a,     // --foreground: oklch(21.03% 0.0014 0)
            text_secondary: 0x3f3f46,
            text_tertiary: 0x6e6e73,    // --muted: oklch(55.17% 0.0028 0)
            text_eyebrow: 0x52525b,
        }
    }

    fn dark() -> Self {
        Self {
            is_dark: true,
            bg_shell: 0x080809,         // --background: oklch(12% 0.0014 0)
            bg_sidebar: 0x101012,
            bg_window: 0x080809,        // --background
            bg_card: 0x18181a,          // --surface: oklch(21.03% 0.0028 0)
            bg_preview_well: 0x111113,
            bg_surface: 0x242426,       // --surface-secondary: oklch(25.70% 0.0021 0)
            bg_surface_hover: 0x29292b, // --surface-tertiary: oklch(27.21% 0.0021 0)
            border: 0x2b2b2d,           // --border: oklch(28% 0.0014 0)
            separator: 0x222224,        // --separator: oklch(25% 0.0014 0)
            accent: 0xfafafa,           // --accent: oklch(0.9848 0 0)
            accent_hover: 0xe4e4e7,
            accent_fg: 0x0c0c0d,        // --accent-foreground: oklch(15% 0 0)
            text_primary: 0xfdfdfd,     // --foreground: oklch(99.11% 0.0014 0)
            text_secondary: 0xe4e4e7,
            text_tertiary: 0xa1a1a3,    // --muted: oklch(70.50% 0.0028 0)
            text_eyebrow: 0x8e8e91,
        }
    }

    fn active_bg(&self) -> gpui::Hsla {
        if self.is_dark {
            hsla(0.0, 0.0, 1.0, 0.12)
        } else {
            hsla(0.0, 0.0, 0.0, 0.08)
        }
    }

    fn hover_bg(&self) -> gpui::Hsla {
        if self.is_dark {
            hsla(0.0, 0.0, 1.0, 0.07)
        } else {
            hsla(0.0, 0.0, 0.0, 0.05)
        }
    }

    fn card_hover_border(&self) -> gpui::Hsla {
        if self.is_dark {
            hsla(0.0, 0.0, 1.0, 0.18)
        } else {
            hsla(0.0, 0.0, 0.0, 0.16)
        }
    }
}

std::thread_local! {
    static CURRENT_THEME: std::cell::Cell<ThemePalette> = const {
        std::cell::Cell::new(ThemePalette {
            is_dark: true,
            bg_shell: 0x080809,
            bg_sidebar: 0x101012,
            bg_window: 0x080809,
            bg_card: 0x18181a,
            bg_preview_well: 0x111113,
            bg_surface: 0x242426,
            bg_surface_hover: 0x29292b,
            border: 0x2b2b2d,
            separator: 0x222224,
            accent: 0xfafafa,
            accent_hover: 0xe4e4e7,
            accent_fg: 0x0c0c0d,
            text_primary: 0xfdfdfd,
            text_secondary: 0xe4e4e7,
            text_tertiary: 0xa1a1a3,
            text_eyebrow: 0x8e8e91,
        })
    };
}

fn t() -> ThemePalette {
    CURRENT_THEME.with(|c| c.get())
}

// Crisp outline icons sourced from IconMCP (https://iconmcp.com)
const ICON_STORE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M5.086 5 L10.914 5 C11.952 5 12.818 5.795 12.907 6.829 L13.314 11.579 C13.414 12.747 12.493 13.75 11.321 13.75 L4.679 13.75 C3.507 13.75 2.586 12.747 2.686 11.579 L3.093 6.829 C3.182 5.795 4.048 5 5.086 5 Z"/><path d="M5.75 7 V4.5 A2.25 2.25 0 0 1 10.25 4.5 V7"/></svg>"#;

const ICON_OWNED_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="2.25" y="2.75" width="11.5" height="10.5" rx="2"/><line x1="7" y1="2.75" x2="7" y2="13.25"/><line x1="2.25" y1="9.5" x2="7" y2="9.5"/><line x1="7" y1="6.5" x2="13.75" y2="6.5"/></svg>"#;

const ICON_ARROW_LEFT_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><g transform="rotate(180 8 8)"><line x1="2.75" y1="8" x2="13.25" y2="8"/><path d="M8.5 3.25 L13.25 8 L8.5 12.75"/></g></svg>"#;

const ICON_SETTINGS_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M6.663 3.269 L6.631 2.646 C6.611 2.246 6.93 1.91 7.33 1.91 L8.67 1.91 C9.07 1.91 9.389 2.246 9.369 2.646 L9.337 3.269 C9.324 3.532 9.459 3.779 9.686 3.911 L10.698 4.495 C10.926 4.626 11.208 4.619 11.428 4.476 L11.953 4.137 C12.289 3.92 12.739 4.028 12.939 4.375 L13.609 5.535 C13.809 5.882 13.678 6.326 13.322 6.508 L12.766 6.793 C12.532 6.912 12.385 7.153 12.385 7.416 L12.385 8.584 C12.385 8.847 12.532 9.088 12.766 9.207 L13.322 9.492 C13.678 9.674 13.809 10.118 13.609 10.465 L12.939 11.625 C12.739 11.972 12.289 12.08 11.953 11.863 L11.428 11.524 C11.208 11.381 10.926 11.374 10.698 11.505 L9.686 12.089 C9.459 12.221 9.324 12.468 9.337 12.731 L9.369 13.354 C9.389 13.754 9.07 14.09 8.67 14.09 L7.33 14.09 C6.93 14.09 6.611 13.754 6.631 13.354 L6.663 12.731 C6.676 12.468 6.541 12.221 6.314 12.089 L5.302 11.505 C5.074 11.374 4.792 11.381 4.572 11.524 L4.047 11.863 C3.711 12.08 3.261 11.972 3.061 11.625 L2.391 10.465 C2.191 10.118 2.322 9.674 2.678 9.492 L3.234 9.207 C3.468 9.088 3.615 8.847 3.615 8.584 L3.615 7.416 C3.615 7.153 3.468 6.912 3.234 6.793 L2.678 6.508 C2.322 6.326 2.191 5.882 2.391 5.535 L3.061 4.375 C3.261 4.028 3.711 3.92 4.047 4.137 L4.572 4.476 C4.792 4.619 5.074 4.626 5.302 4.495 L6.314 3.911 C6.541 3.779 6.676 3.532 6.663 3.269 Z"/><circle cx="8" cy="8" r="2"/></svg>"#;

const ICON_POS_TL_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><g transform="rotate(-90 8 8)"><line x1="3.5" y1="12.5" x2="12.5" y2="3.5"/><path d="M6 3.5 L12.5 3.5 L12.5 10"/></g></svg>"#;

const ICON_POS_TR_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><line x1="3.5" y1="12.5" x2="12.5" y2="3.5"/><path d="M6 3.5 L12.5 3.5 L12.5 10"/></svg>"#;

const ICON_POS_CENTER_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="2.25" y="2.75" width="11.5" height="10.5" rx="2"/><line x1="4.75" y1="5.5" x2="11.25" y2="5.5"/><line x1="6.25" y1="8" x2="9.75" y2="8"/><line x1="5.25" y1="10.5" x2="10.75" y2="10.5"/></svg>"#;

const ICON_POS_BR_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><g transform="rotate(90 8 8)"><line x1="3.5" y1="12.5" x2="12.5" y2="3.5"/><path d="M6 3.5 L12.5 3.5 L12.5 10"/></g></svg>"#;

const ICON_THEME_SYSTEM_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="1.75" y="2.5" width="12.5" height="8.5" rx="2"/><line x1="8" y1="11" x2="8" y2="13.5"/><line x1="5.25" y1="13.5" x2="10.75" y2="13.5"/></svg>"#;

const ICON_THEME_LIGHT_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="8" r="2.75"/><line x1="8" y1="3.25" x2="8" y2="2"/><line x1="11.358757210636101" y1="4.6412427893639" x2="12.242640687119286" y2="3.7573593128807152"/><line x1="12.75" y1="8" x2="14" y2="8"/><line x1="11.358757210636101" y1="11.3587572106361" x2="12.242640687119286" y2="12.242640687119284"/><line x1="8" y1="12.75" x2="8" y2="14"/><line x1="4.6412427893639" y1="11.358757210636101" x2="3.7573593128807152" y2="12.242640687119286"/><line x1="3.25" y1="8" x2="2" y2="8"/><line x1="4.641242789363899" y1="4.6412427893639" x2="3.7573593128807143" y2="3.7573593128807152"/></svg>"#;

const ICON_THEME_DARK_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M13.5 9.5 A5.75 5.75 0 1 1 6.5 2.5 A5 5 0 0 0 13.5 9.5 Z"/></svg>"#;

const ICON_CHEVRON_DOWN_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><g transform="rotate(90 8 8)"><path d="M5.875 3.75 L10.125 8 L5.875 12.25"/></g></svg>"#;

#[derive(Clone, Copy)]
struct WidgetPack {
    id: &'static str,
    name: &'static str,
    author: &'static str,
    description: &'static str,
    kinds: &'static [WidgetKind],
}

const PACKS: &[WidgetPack] = &[
    WidgetPack {
        id: "essential",
        name: "Essential Pack",
        author: "Alaat",
        description: "Minimal digital clock and dark square date card.",
        kinds: &[WidgetKind::DigitalClock, WidgetKind::Date],
    },
    WidgetPack {
        id: "minimal-dots",
        name: "Minimal Dots Pack",
        author: "Alaat",
        description: "Day & year dot matrices with live calendars.",
        kinds: &[
            WidgetKind::DayProgress,
            WidgetKind::YearProgress,
            WidgetKind::MonthCalendar,
            WidgetKind::WeekStrip,
            WidgetKind::CalendarSplit,
        ],
    },
];

pub struct ManagerView {
    hwnd_configured: bool,
    open_pack: Option<&'static str>,
    installed_fonts: Vec<String>,
    fonts_loaded: bool,
    font_dropdown_open: bool,
}

impl ManagerView {
    pub fn new() -> Self {
        Self {
            hwnd_configured: false,
            open_pack: None,
            installed_fonts: Vec::new(),
            fonts_loaded: false,
            font_dropdown_open: false,
        }
    }

    fn ensure_fonts_loaded(&mut self, cx: &Context<Self>) {
        if self.fonts_loaded {
            return;
        }
        let mut names = cx.text_system().all_font_names();
        names.sort_by_key(|n| n.to_ascii_lowercase());
        names.dedup();
        self.installed_fonts = names;
        self.fonts_loaded = true;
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

    fn apply_pack(kinds: &'static [WidgetKind], cx: &mut App) {
        {
            let state = cx.global_mut::<AppRuntimeState>();
            let (cw, ch) = state.canvas_size;
            for w in &mut state.persisted.widgets {
                if kinds.contains(&w.kind) {
                    w.enabled = true;
                    let (ww, wh) = w.logical_size();
                    let (cx_pos, cy_pos) =
                        clamp_to_canvas(w.x as f32, w.y as f32, ww, wh, cw, ch);
                    w.x = cx_pos.round() as i32;
                    w.y = cy_pos.round() as i32;
                }
            }
            state.persisted.widgets_visible = true;
            state.save();
        }
        Self::refresh_canvas(cx);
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
        _widgets_visible: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .w(px(60.0))
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .py(px(16.0))
            .gap(px(8.0))
            .bg(rgb(t().bg_sidebar))
            .border_r_1()
            .border_color(rgb(t().separator))
            .child(sidebar_icon_btn(
                "tab-store",
                ICON_STORE_SVG,
                None,
                active_tab == SidebarTab::Widgets,
                cx.listener(|this, _, _, cx| {
                    this.open_pack = None;
                    cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::Widgets;
                    cx.notify();
                }),
            ))
            .child(sidebar_icon_btn(
                "tab-owned",
                ICON_OWNED_SVG,
                if in_use_count > 0 {
                    Some(in_use_count)
                } else {
                    None
                },
                active_tab == SidebarTab::InUse,
                cx.listener(|_, _, _, cx| {
                    cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::InUse;
                    cx.notify();
                }),
            ))
            .child(div().flex_1())
            .child(sidebar_icon_btn(
                "tab-settings",
                ICON_SETTINGS_SVG,
                None,
                active_tab == SidebarTab::Settings,
                cx.listener(|_, _, _, cx| {
                    cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::Settings;
                    cx.notify();
                }),
            ))
    }

    fn render_settings_tab(
        &self,
        widgets_visible: bool,
        in_use_count: usize,
        theme_mode: ThemeMode,
        widget_font: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let combobox_open = self.font_dropdown_open;
        let current_font_display = widget_font.clone();

        let font_trigger = div()
            .id("font-combobox-trigger")
            .w_full()
            .h(px(36.0))
            .px(px(12.0))
            .rounded(px(4.0))
            .bg(rgb(t().bg_surface))
            .border_1()
            .border_color(if combobox_open {
                rgb(t().text_tertiary)
            } else {
                rgb(t().border)
            })
            .flex()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(t().bg_surface_hover)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.font_dropdown_open = !this.font_dropdown_open;
                cx.notify();
            }))
            .child(
                div()
                    .font_family(gpui::SharedString::from(current_font_display.clone()))
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(t().text_primary))
                    .child(current_font_display),
            )
            .child(
                svg()
                    .data(ICON_CHEVRON_DOWN_SVG)
                    .size(px(15.0))
                    .text_color(rgb(t().text_tertiary)),
            );

        let mut font_buttons = div().w_full().flex().flex_col().gap(px(6.0)).child(font_trigger);

        if combobox_open {
            let mut font_list = div().flex().flex_col().gap(px(2.0));
            for font_name in &self.installed_fonts {
                let is_active = widget_font.eq_ignore_ascii_case(font_name);
                let fname = font_name.clone();
                let display_name = font_name.clone();
                font_list = font_list.child(
                    div()
                        .id(gpui::SharedString::from(format!("font-{}", font_name)))
                        .h(px(32.0))
                        .px(px(10.0))
                        .rounded(px(4.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .bg(if is_active {
                            rgb(t().accent)
                        } else {
                            hsla(0.0, 0.0, 0.0, 0.0)
                        })
                        .cursor_pointer()
                        .hover(|s| {
                            s.bg(if is_active {
                                rgb(t().accent_hover)
                            } else {
                                rgb(t().bg_surface_hover)
                            })
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            {
                                let state = cx.global_mut::<AppRuntimeState>();
                                state.persisted.widget_font = fname.clone();
                                state.save();
                            }
                            this.font_dropdown_open = false;
                            Self::refresh_canvas(cx);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .font_family(gpui::SharedString::from(display_name.clone()))
                                .text_size(px(13.0))
                                .font_weight(if is_active {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if is_active {
                                    rgb(t().accent_fg)
                                } else {
                                    rgb(t().text_primary)
                                })
                                .child(display_name),
                        )
                        .when(is_active, |el| {
                            el.child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(t().accent_fg))
                                    .child("Active"),
                            )
                        }),
                );
            }

            font_buttons = font_buttons.child(
                div()
                    .id("installed-fonts-scroll")
                    .w_full()
                    .h(px(240.0))
                    .p(px(4.0))
                    .rounded(px(4.0))
                    .bg(rgb(t().bg_preview_well))
                    .border_1()
                    .border_color(rgb(t().border))
                    .overflow_y_scroll()
                    .child(font_list),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(
                div()
                    .pb(px(16.0))
                    .border_b_1()
                    .border_color(rgb(t().separator))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(24.0))
                            .line_height(px(28.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(t().text_primary))
                            .child("Settings"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(rgb(t().text_tertiary))
                            .child("Manager appearance and desktop canvas controls."),
                    ),
            )
            // Manager-only Theme Mode selector with IconMCP icons (System / Light / Dark)
            .child(
                div()
                    .p(px(16.0))
                    .rounded(px(4.0))
                    .bg(rgb(t().bg_card))
                    .border_1()
                    .border_color(rgb(t().border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(t().text_primary))
                                    .child("Appearance"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(t().text_tertiary))
                                    .child("Applies to the manager window only (desktop widgets stay unchanged)."),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(theme_mode_button(
                                "theme-system",
                                "System",
                                ICON_THEME_SYSTEM_SVG,
                                theme_mode == ThemeMode::System,
                                cx.listener(|_, _, _, cx| {
                                    let state = cx.global_mut::<AppRuntimeState>();
                                    state.persisted.theme_mode = ThemeMode::System;
                                    state.save();
                                    cx.notify();
                                }),
                            ))
                            .child(theme_mode_button(
                                "theme-light",
                                "Light",
                                ICON_THEME_LIGHT_SVG,
                                theme_mode == ThemeMode::Light,
                                cx.listener(|_, _, _, cx| {
                                    let state = cx.global_mut::<AppRuntimeState>();
                                    state.persisted.theme_mode = ThemeMode::Light;
                                    state.save();
                                    cx.notify();
                                }),
                            ))
                            .child(theme_mode_button(
                                "theme-dark",
                                "Dark",
                                ICON_THEME_DARK_SVG,
                                theme_mode == ThemeMode::Dark,
                                cx.listener(|_, _, _, cx| {
                                    let state = cx.global_mut::<AppRuntimeState>();
                                    state.persisted.theme_mode = ThemeMode::Dark;
                                    state.save();
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            // Widget font family selector
            .child(
                div()
                    .p(px(16.0))
                    .rounded(px(4.0))
                    .bg(rgb(t().bg_card))
                    .border_1()
                    .border_color(rgb(t().border))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(t().text_primary))
                                    .child("Widget Font"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(t().text_tertiary))
                                    .child(format!(
                                        "{} installed fonts · Current: {}",
                                        self.installed_fonts.len(),
                                        widget_font
                                    )),
                            ),
                    )
                    .child(font_buttons),
            )
            .child(
                div()
                    .p(px(16.0))
                    .rounded(px(4.0))
                    .bg(rgb(t().bg_card))
                    .border_1()
                    .border_color(rgb(t().border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(t().text_primary))
                                    .child("Desktop Canvas"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(t().text_tertiary))
                                    .child(format!(
                                        "{} active · 20px safe area · 20px grid step",
                                        in_use_count
                                    )),
                            ),
                    )
                    .child(action_button(
                        "settings-toggle-canvas",
                        if widgets_visible {
                            "Hide All"
                        } else {
                            "Show All"
                        },
                        !widgets_visible,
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
            .child(
                div()
                    .p(px(16.0))
                    .rounded(px(4.0))
                    .bg(rgb(t().bg_card))
                    .border_1()
                    .border_color(rgb(t().border))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(t().text_primary))
                                    .child("System Tray"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(t().text_tertiary))
                                    .child("Closing this window hides it to the tray while widgets keep running."),
                            ),
                    )
                    .child(action_button(
                        "settings-quit",
                        "Quit Alaat",
                        false,
                        cx.listener(|_, _, _, cx| {
                            cx.global_mut::<AppRuntimeState>().save();
                            cx.quit();
                        }),
                    )),
            )
    }

    fn render_widget_preview(&self, cfg: &WidgetConfig) -> gpui::AnyElement {
        match cfg.kind {
            WidgetKind::DigitalClock => div()
                .w(px(96.0))
                .h(px(52.0))
                .rounded(px(4.0))
                .bg(rgb(0x09090b))
                .border_1()
                .border_color(hsla(0.0, 0.0, 1.0, 0.08))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(20.0))
                        .font_weight(FontWeight::LIGHT)
                        .text_color(rgb(t().text_primary))
                        .child(cfg.format_time()),
                )
                .into_any_element(),
            WidgetKind::Date => div()
                .size(px(54.0))
                .rounded(px(4.0))
                .bg(rgb(0x09090b))
                .border_1()
                .border_color(hsla(0.0, 0.0, 1.0, 0.08))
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
                                .text_size(px(8.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xd4d4d8))
                                .child(cfg.format_weekday_short()),
                        )
                        .child(
                            div()
                                .text_size(px(8.5))
                                .text_color(rgb(t().text_tertiary))
                                .child(cfg.format_month_short()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(24.0))
                        .line_height(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(t().text_primary))
                        .child(cfg.format_day_num()),
                )
                .into_any_element(),
            WidgetKind::DayProgress => div()
                .size(px(54.0))
                .p(px(6.0))
                .rounded(px(4.0))
                .bg(rgb(0xf4f4f5))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(7.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t().accent_fg))
                        .child("Day"),
                )
                .child(
                    div()
                        .flex_1()
                        .child(crate::desktop_canvas::render_dot_matrix(6, 4, 0.67)),
                )
                .into_any_element(),
            WidgetKind::YearProgress => div()
                .size(px(54.0))
                .p(px(5.0))
                .rounded(px(4.0))
                .bg(rgb(0xf4f4f5))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(7.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t().accent_fg))
                        .child("Year"),
                )
                .child(
                    div()
                        .flex_1()
                        .child(crate::desktop_canvas::render_dot_matrix(10, 7, 0.31)),
                )
                .into_any_element(),
            WidgetKind::MonthCalendar => div()
                .size(px(54.0))
                .p(px(5.0))
                .rounded(px(4.0))
                .bg(rgb(0xf4f4f5))
                .flex()
                .flex_col()
                .justify_between()
                .child(
                    div()
                        .text_size(px(7.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t().accent_fg))
                        .child(cfg.format_month_short()),
                )
                .child(
                    div()
                        .size(px(16.0))
                        .rounded(px(4.0))
                        .bg(rgb(t().accent_fg))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(8.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(t().text_primary))
                        .child(cfg.format_day_num()),
                )
                .into_any_element(),
            WidgetKind::WeekStrip => div()
                .w(px(96.0))
                .h(px(48.0))
                .p(px(6.0))
                .rounded(px(4.0))
                .bg(rgb(0xf4f4f5))
                .flex()
                .flex_col()
                .justify_between()
                .child(
                    div()
                        .text_size(px(7.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t().accent_fg))
                        .child(cfg.format_month_short()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_size(px(7.0)).text_color(rgb(0x52525b)).child("Mo"))
                        .child(div().text_size(px(7.0)).text_color(rgb(0x52525b)).child("Tu"))
                        .child(
                            div()
                                .size(px(14.0))
                                .rounded(px(4.0))
                                .bg(rgb(t().accent_fg))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(7.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(t().text_primary))
                                .child(cfg.format_day_num()),
                        )
                        .child(div().text_size(px(7.0)).text_color(rgb(0x52525b)).child("Th"))
                        .child(div().text_size(px(7.0)).text_color(rgb(0x52525b)).child("Fr")),
                )
                .into_any_element(),
            WidgetKind::CalendarSplit => div()
                .w(px(96.0))
                .h(px(48.0))
                .p(px(6.0))
                .rounded(px(4.0))
                .bg(rgb(0xf4f4f5))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(7.0))
                                .text_color(rgb(0x52525b))
                                .child(cfg.format_month_short()),
                        )
                        .child(
                            div()
                                .text_size(px(18.0))
                                .line_height(px(18.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(t().accent_fg))
                                .child(cfg.format_day_num()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(6.5))
                        .line_height(px(8.5))
                        .text_color(rgb(0x52525b))
                        .child("M T W\n1 2 3\n4 5 6"),
                )
                .into_any_element(),
        }
    }

    fn render_store_tab(
        &self,
        all_widgets: Vec<WidgetConfig>,
        widgets_visible: bool,
        in_use_count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // If a pack is opened, show all individual widgets inside that pack.
        if let Some(pack_id) = self.open_pack {
            if let Some(pack) = PACKS.iter().find(|p| p.id == pack_id) {
                return self
                    .render_pack_detail(pack, all_widgets, cx)
                    .into_any_element();
            }
        }

        let mut grid_row = div().flex().items_stretch().gap(px(16.0));

        for pack in PACKS {
            let pack_widgets: Vec<&WidgetConfig> = all_widgets
                .iter()
                .filter(|w| pack.kinds.contains(&w.kind))
                .collect();
            let active_in_pack = pack_widgets.iter().filter(|w| w.enabled).count();
            let total_in_pack = pack_widgets.len();
            let all_active = total_in_pack > 0 && active_in_pack == total_in_pack;

            // Top image box: shows max 3 pinned widget previews inside.
            let mut preview_box = div()
                .w_full()
                .h(px(120.0))
                .px(px(14.0))
                .rounded(px(4.0))
                .bg(rgb(t().bg_preview_well))
                .border_1()
                .border_color(hsla(0.0, 0.0, 1.0, 0.06))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .overflow_hidden();

            for cfg in pack_widgets.iter().take(3) {
                preview_box = preview_box.child(self.render_widget_preview(cfg));
            }

            let pack_id = pack.id;
            let pack_kinds = pack.kinds;
            let author_initial = pack.author.chars().next().unwrap_or('A').to_string();

            // Vertical card matching the reference:
            // Top preview (1-3 pinned widgets) -> Name -> Count + Description -> By Author -> [Open] [Apply All]
            grid_row = grid_row.child(
                div()
                    .w(px(286.0))
                    .p(px(16.0))
                    .rounded(px(4.0))
                    .bg(rgb(t().bg_card))
                    .border_1()
                    .border_color(hsla(0.0, 0.0, 1.0, 0.08))
                    .hover(|s| s.border_color(t().card_hover_border()))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(preview_box)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(17.5))
                                    .line_height(px(21.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(t().text_primary))
                                    .child(pack.name),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgb(t().text_tertiary))
                                    .child(format!(
                                        "{} widgets · {}/{} active",
                                        total_in_pack, active_in_pack, total_in_pack
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .line_height(px(17.0))
                                    .text_color(rgb(t().text_eyebrow))
                                    .child(pack.description),
                            ),
                    )
                    // Publisher row ("By <Author>")
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .size(px(20.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(t().bg_surface_hover))
                                    .border_1()
                                    .border_color(hsla(0.0, 0.0, 1.0, 0.10))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(10.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(t().text_primary))
                                    .child(author_initial),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgb(t().text_tertiary))
                                    .child(format!("By {}", pack.author)),
                            ),
                    )
                    .child(div().flex_1())
                    // Buttons below Name / Publisher: Open + Apply All
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div().flex_1().child(action_button(
                                    format!("open-pack-{}", pack.id),
                                    "Open",
                                    false,
                                    cx.listener(move |this, _, _, cx| {
                                        this.open_pack = Some(pack_id);
                                        cx.notify();
                                    }),
                                )),
                            )
                            .child(
                                div().flex_1().child(action_button(
                                    format!("apply-pack-{}", pack.id),
                                    if all_active { "Applied" } else { "Apply All" },
                                    !all_active,
                                    cx.listener(move |_, _, _, cx| {
                                        Self::apply_pack(pack_kinds, cx);
                                        cx.notify();
                                    }),
                                )),
                            ),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(
                div()
                    .pb(px(16.0))
                    .border_b_1()
                    .border_color(rgb(t().separator))
                    .flex()
                    .items_end()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(24.0))
                                    .line_height(px(28.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(t().text_primary))
                                    .child("Store"),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgb(t().text_tertiary))
                                    .child(format!(
                                        "{} packs · {} widgets active on desktop.",
                                        PACKS.len(),
                                        in_use_count
                                    )),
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
            .child(grid_row)
            .into_any_element()
    }

    fn render_pack_detail(
        &self,
        pack: &'static WidgetPack,
        all_widgets: Vec<WidgetConfig>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pack_widgets: Vec<WidgetConfig> = all_widgets
            .into_iter()
            .filter(|w| pack.kinds.contains(&w.kind))
            .collect();

        let mut grid = div().flex().flex_col().gap(px(16.0));
        for chunk in pack_widgets.chunks(2) {
            let mut row = div().flex().items_stretch().gap(px(16.0));
            for cfg in chunk {
                let wid = cfg.id.clone();
                let enabled = cfg.enabled;
                let (dw, dh) = cfg.kind.default_size();
                let size_label = match cfg.kind {
                    WidgetKind::DigitalClock => "128px text".to_string(),
                    _ => format!("{} × {}", dw as i32, dh as i32),
                };
                let author_initial = pack.author.chars().next().unwrap_or('A').to_string();

                // Same vertical card anatomy as the Store pack cards
                row = row.child(
                    div()
                        .w(px(286.0))
                        .p(px(18.0))
                        .rounded(px(4.0))
                        .bg(rgb(t().bg_card))
                        .border_1()
                        .border_color(rgb(t().border))
                        .hover(|s| s.border_color(t().card_hover_border()))
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .child(
                            div()
                                .w_full()
                                .h(px(120.0))
                                .px(px(14.0))
                                .rounded(px(4.0))
                                .bg(rgb(t().bg_preview_well))
                                .border_1()
                                .border_color(hsla(0.0, 0.0, 1.0, 0.06))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(self.render_widget_preview(cfg)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .text_size(px(17.0))
                                        .line_height(px(21.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(t().text_primary))
                                        .child(cfg.kind.display_name()),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(rgb(t().text_tertiary))
                                        .child(format!(
                                            "{} · {}",
                                            size_label,
                                            if enabled { "Owned" } else { "Available" }
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .size(px(20.0))
                                        .rounded(px(4.0))
                                        .bg(rgb(t().bg_surface_hover))
                                        .border_1()
                                        .border_color(hsla(0.0, 0.0, 1.0, 0.10))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(t().text_primary))
                                        .child(author_initial),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(rgb(t().text_tertiary))
                                        .child(format!("By {}", pack.author)),
                                ),
                        )
                        .child(div().flex_1())
                        .child(
                            div().w_full().child(action_button(
                                format!("detail-toggle-{}", cfg.id),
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
            grid = grid.child(row);
        }

        let pack_kinds = pack.kinds;

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(
                div()
                    .pb(px(16.0))
                    .border_b_1()
                    .border_color(rgb(t().separator))
                    .flex()
                    .items_end()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("back-to-store")
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(t().text_secondary))
                                    .hover(|s| s.text_color(rgb(t().text_primary)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_pack = None;
                                        cx.notify();
                                    }))
                                    .child(
                                        svg()
                                            .data(ICON_ARROW_LEFT_SVG)
                                            .size(px(14.0))
                                            .text_color(rgb(t().text_secondary)),
                                    )
                                    .child("Back to Store"),
                            )
                            .child(
                                div()
                                    .text_size(px(24.0))
                                    .line_height(px(28.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(t().text_primary))
                                    .child(pack.name),
                            ),
                    )
                    .child(action_button(
                        format!("detail-apply-{}", pack.id),
                        "Apply All",
                        true,
                        cx.listener(move |_, _, _, cx| {
                            Self::apply_pack(pack_kinds, cx);
                            cx.notify();
                        }),
                    )),
            )
            .child(grid)
    }

    fn render_owned_tab(
        &self,
        active_widgets: Vec<WidgetConfig>,
        widgets_visible: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if active_widgets.is_empty() {
            return div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .py(px(80.0))
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(t().text_primary))
                        .child("No launched widgets"),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(rgb(t().text_tertiary))
                        .child("Open the Store to apply a pack or add widgets."),
                )
                .child(
                    div().pt(px(8.0)).child(action_button(
                        "go-to-store",
                        "Open Store",
                        true,
                        cx.listener(|this, _, _, cx| {
                            this.open_pack = None;
                            cx.global_mut::<AppRuntimeState>().active_tab = SidebarTab::Widgets;
                            cx.notify();
                        }),
                    )),
                )
                .into_any_element();
        }

        let mut list = div().flex().flex_col().gap(px(14.0)).child(
            div()
                .pb(px(16.0))
                .border_b_1()
                .border_color(hsla(0.0, 0.0, 1.0, 0.07))
                .flex()
                .items_end()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(24.0))
                                .line_height(px(28.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(t().text_primary))
                                .child("Owned"),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(rgb(t().text_tertiary))
                                .child(if widgets_visible {
                                    "Launched widgets currently active on your desktop."
                                } else {
                                    "Canvas is hidden — click Show All to display."
                                }),
                        ),
                )
                .child(action_button(
                    "owned-toggle-visibility",
                    if widgets_visible {
                        "Hide All"
                    } else {
                        "Show All"
                    },
                    !widgets_visible,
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
        );

        let mut grid = div().flex().flex_col().gap(px(16.0));
        for chunk in active_widgets.chunks(2) {
            let mut row = div().flex().items_stretch().gap(px(16.0));
            for cfg in chunk {
                let id_remove = cfg.id.clone();
                let id_24h = cfg.id.clone();
                let id_sec = cfg.id.clone();
                let id_date = cfg.id.clone();
                let id_tl = cfg.id.clone();
                let id_tr = cfg.id.clone();
                let id_c = cfg.id.clone();
                let id_br = cfg.id.clone();
                let (ew, eh) = cfg.logical_size();

                // Same vertical card anatomy as Store & Pack detail, with icon position buttons.
                row = row.child(
                    div()
                        .w(px(286.0))
                        .p(px(18.0))
                        .rounded(px(4.0))
                        .bg(rgb(t().bg_card))
                        .border_1()
                        .border_color(rgb(t().border))
                        .hover(|s| s.border_color(t().card_hover_border()))
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .child(
                            div()
                                .w_full()
                                .h(px(120.0))
                                .px(px(14.0))
                                .rounded(px(4.0))
                                .bg(rgb(t().bg_preview_well))
                                .border_1()
                                .border_color(hsla(0.0, 0.0, 1.0, 0.06))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(self.render_widget_preview(cfg)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(17.0))
                                        .line_height(px(21.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(t().text_primary))
                                        .child(cfg.kind.display_name()),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(rgb(t().text_tertiary))
                                        .child(format!(
                                            "({}, {})  ·  {} × {} px",
                                            cfg.x, cfg.y, ew as i32, eh as i32
                                        )),
                                ),
                        )
                        .when(cfg.kind == WidgetKind::DigitalClock, |el| {
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(chip_button(
                                        format!("24h-{}", cfg.id),
                                        "24h",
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
                                        "Sec",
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
                                        "Date",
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
                        .child(div().flex_1())
                        // Icon position buttons + Remove action
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(icon_action_button(
                                            format!("tl-{}", cfg.id),
                                            ICON_POS_TL_SVG,
                                            cx.listener(move |_, _, _, cx| {
                                                Self::snap_widget(&id_tl, Anchor::TopLeft, cx);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(icon_action_button(
                                            format!("tr-{}", cfg.id),
                                            ICON_POS_TR_SVG,
                                            cx.listener(move |_, _, _, cx| {
                                                Self::snap_widget(&id_tr, Anchor::TopRight, cx);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(icon_action_button(
                                            format!("c-{}", cfg.id),
                                            ICON_POS_CENTER_SVG,
                                            cx.listener(move |_, _, _, cx| {
                                                Self::snap_widget(&id_c, Anchor::Center, cx);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(icon_action_button(
                                            format!("br-{}", cfg.id),
                                            ICON_POS_BR_SVG,
                                            cx.listener(move |_, _, _, cx| {
                                                Self::snap_widget(&id_br, Anchor::BottomRight, cx);
                                                cx.notify();
                                            }),
                                        )),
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
                        ),
                );
            }
            grid = grid.child(row);
        }

        list.child(grid).into_any_element()
    }
}

enum Anchor {
    TopLeft,
    TopRight,
    Center,
    BottomRight,
}

fn sidebar_icon_btn(
    id: &'static str,
    icon_svg: &'static [u8],
    count: Option<usize>,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let fg = if active { t().text_primary } else { t().text_tertiary };

    div()
        .id(id)
        .relative()
        .size(px(36.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(if active {
            t().active_bg()
        } else {
            hsla(0.0, 0.0, 0.0, 0.0)
        })
        .border_1()
        .border_color(if active {
            t().active_bg()
        } else {
            hsla(0.0, 0.0, 0.0, 0.0)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if active {
                t().active_bg()
            } else {
                t().hover_bg()
            })
        })
        .on_click(on_click)
        .child(svg().data(icon_svg).size(px(18.0)).text_color(rgb(fg)))
        .when_some(count, |el, c| {
            el.child(
                div()
                    .absolute()
                    .top(px(4.0))
                    .right(px(4.0))
                    .min_w(px(14.0))
                    .h(px(14.0))
                    .px(px(3.0))
                    .rounded(px(999.0))
                    .bg(rgb(t().text_primary))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(9.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(t().accent_fg))
                    .child(c.to_string()),
            )
        })
}

fn theme_mode_button(
    id: &'static str,
    label: &'static str,
    icon_svg: &'static [u8],
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let fg = if active {
        t().accent_fg
    } else {
        t().text_secondary
    };

    // HeroUI v3 `.button.button--sm` pill shape
    div()
        .id(id)
        .h(px(32.0))
        .px(px(12.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .bg(if active {
            rgb(t().accent)
        } else {
            rgb(t().bg_surface)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if active {
                rgb(t().accent_hover)
            } else {
                rgb(t().bg_surface_hover)
            })
        })
        .on_click(on_click)
        .child(svg().data(icon_svg).size(px(14.0)).text_color(rgb(fg)))
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(fg))
                .child(label),
        )
}

fn icon_action_button(
    id: impl Into<gpui::ElementId>,
    icon_svg: &'static [u8],
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    // HeroUI v3 `.button.button--icon-only.button--sm`
    div()
        .id(id)
        .size(px(32.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(t().bg_surface))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(t().bg_surface_hover)))
        .on_click(on_click)
        .child(svg().data(icon_svg).size(px(15.0)).text_color(rgb(t().text_secondary)))
}

fn action_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    primary: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    // HeroUI v3 `.button.button--sm` (`.button--primary` / `.button--secondary`)
    div()
        .id(id)
        .h(px(32.0))
        .px(px(14.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(if primary {
            rgb(t().accent)
        } else {
            rgb(t().bg_surface)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if primary {
                rgb(t().accent_hover)
            } else {
                rgb(t().bg_surface_hover)
            })
        })
        .on_click(on_click)
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if primary {
            rgb(t().accent_fg)
        } else {
            rgb(t().text_secondary)
        })
        .child(label.into())
}

fn chip_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    // HeroUI v3 `.chip` (`.chip--primary.chip--accent` / `.chip--default`)
    div()
        .id(id)
        .h(px(26.0))
        .px(px(10.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(if active {
            rgb(t().accent)
        } else {
            rgb(t().bg_surface)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if active {
                rgb(t().accent_hover)
            } else {
                rgb(t().bg_surface_hover)
            })
        })
        .on_click(on_click)
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active {
            rgb(t().accent_fg)
        } else {
            rgb(t().text_secondary)
        })
        .child(label.into())
}

impl Render for ManagerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_hwnd_setup(window, cx);
        self.ensure_fonts_loaded(cx);
        let theme_mode = cx.global::<AppRuntimeState>().persisted.theme_mode;
        let theme = match theme_mode {
            ThemeMode::System => ThemePalette::from_appearance(window.appearance()),
            ThemeMode::Light => ThemePalette::light(),
            ThemeMode::Dark => ThemePalette::dark(),
        };
        CURRENT_THEME.with(|c| c.set(theme));

        let (active_tab, widgets_visible, widget_font, all_widgets, active_widgets) = {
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
                state.persisted.widget_font.clone(),
                all,
                active,
            )
        };

        let in_use_count = active_widgets.len();

        let body = match active_tab {
            SidebarTab::Widgets => self
                .render_store_tab(all_widgets, widgets_visible, in_use_count, cx)
                .into_any_element(),
            SidebarTab::InUse => self
                .render_owned_tab(active_widgets, widgets_visible, cx)
                .into_any_element(),
            SidebarTab::Settings => self
                .render_settings_tab(widgets_visible, in_use_count, theme_mode, widget_font, cx)
                .into_any_element(),
        };

        div()
            .size_full()
            .flex()
            .bg(rgb(t().bg_shell))
            .text_color(rgb(t().text_primary))
            .child(self.render_sidebar(active_tab, in_use_count, widgets_visible, cx))
            .child(
                div()
                    .id("manager-content-scroll")
                    .flex_1()
                    .h_full()
                    .bg(rgb(t().bg_window))
                    .p(px(28.0))
                    .overflow_y_scroll()
                    .child(body),
            )
    }
}
